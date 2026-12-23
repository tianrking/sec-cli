mod args;
pub mod http;
mod protocol;
mod schema;
pub mod setup;

use std::sync::Arc;

use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::{Mutex, Semaphore},
    task::JoinSet,
};

use crate::sec::{SecClient, find_matches, supported_parsers};

use args::{
    agent_pack_query, company_report_query, compare_query, daily_query, dcf_query, diff_query,
    document_query, document_read_query, efts_query, eightk_exhibit_query, eightk_query,
    fact_query, filing_query, foreign_query, form4_query, fund_query, health_score_query,
    ixbrl_query, metrics_query, parse_query, prospectus_query, proxy_query, report_kind,
    report_query, schedule13_query, search_inputs, section_query, statement_query, stitch_query,
    table_query, thirteenf_query, timeline_query, verify_query,
};
pub use protocol::DEFAULT_MAX_REPLY_BYTES;
use protocol::{
    RpcRequest, error_response, initialize_result, success_response, tool_error, tool_success,
};
use schema::tools;

const MAX_CONCURRENT_REQUESTS: usize = 8;

pub async fn serve_stdio(client: SecClient, max_reply_bytes: usize) -> Result<()> {
    let client = Arc::new(client);
    let stdout = Arc::new(Mutex::new(tokio::io::stdout()));
    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT_REQUESTS));
    let mut reader = BufReader::new(tokio::io::stdin()).lines();
    let mut tasks = JoinSet::new();

    while let Some(line) = reader.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let permit = semaphore.clone().acquire_owned().await?;
        let client = Arc::clone(&client);
        let stdout = Arc::clone(&stdout);

        tasks.spawn(async move {
            let _permit = permit;
            let request_id = extract_request_id(&line);
            let inner =
                tokio::spawn(async move { handle_line(&client, &line, max_reply_bytes).await })
                    .await;

            let response = match inner {
                Ok(maybe_response) => maybe_response,
                Err(join_error) => request_id.map(|id| {
                    error_response(
                        Some(id),
                        -32603,
                        format!("internal MCP task panicked: {join_error}"),
                    )
                }),
            };

            if let Some(response) = response
                && let Ok(encoded) = serde_json::to_string(&response)
            {
                let mut writer = stdout.lock().await;
                let _ = writer.write_all(encoded.as_bytes()).await;
                let _ = writer.write_all(b"\n").await;
                let _ = writer.flush().await;
            }
        });
    }

    while tasks.join_next().await.is_some() {}
    Ok(())
}

pub(crate) async fn handle_line(
    client: &SecClient,
    line: &str,
    default_max_reply_bytes: usize,
) -> Option<Value> {
    let request = match serde_json::from_str::<RpcRequest>(line) {
        Ok(request) => request,
        Err(error) => return Some(error_response(None, -32700, error.to_string())),
    };

    let Some(id) = request.id.clone() else {
        return None;
    };

    match request.method.as_str() {
        "initialize" => Some(success_response(id, initialize_result())),
        "ping" => Some(success_response(id, json!({}))),
        "tools/list" => Some(success_response(id, json!({ "tools": tools() }))),
        "tools/call" => {
            let params = request.params.unwrap_or_default();
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(error_response(
                    Some(id),
                    -32602,
                    "tools/call requires params.name",
                ));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let max_reply_bytes = args
                .get("max_reply_bytes")
                .and_then(Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(default_max_reply_bytes);

            let result = match call_tool(client, name, &args).await {
                Ok(data) => tool_success(data, max_reply_bytes),
                Err(error) => tool_error(error.to_string()),
            };
            Some(success_response(id, result))
        }
        other => Some(error_response(
            Some(id),
            -32601,
            format!("unsupported MCP method '{other}'"),
        )),
    }
}

fn extract_request_id(line: &str) -> Option<Value> {
    serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|value| value.get("id").cloned())
        .filter(|id| !id.is_null())
}

async fn call_tool(client: &SecClient, name: &str, args: &Value) -> Result<Value> {
    let data = match name {
        "sec_forms" => json!(supported_parsers()),
        "sec_filings" => json!(client.filings(filing_query(client, args).await?).await?),
        "sec_daily" => {
            let explicit_date = args
                .get("date")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty());
            let query = daily_query(args).await?;
            let records = if explicit_date {
                client.daily_filings(query).await?
            } else {
                client.daily_filings_or_previous(query).await?
            };
            json!(records)
        }
        "sec_efts" => json!(client.efts_search(efts_query(client, args).await?).await?),
        "sec_facts" => json!(client.facts(fact_query(client, args).await?).await?),
        "sec_statements" => json!(
            client
                .financial_statements(statement_query(client, args).await?)
                .await?
        ),
        "sec_stitch" => json!(
            client
                .stitched_statements(stitch_query(client, args).await?)
                .await?
        ),
        "sec_metrics" => json!(
            client
                .financial_metrics(metrics_query(client, args).await?)
                .await?
        ),
        "sec_scores" => json!(
            client
                .health_scores(health_score_query(client, args).await?)
                .await?
        ),
        "sec_agent_pack" => json!(
            client
                .agent_pack(agent_pack_query(client, args).await?)
                .await?
        ),
        "sec_diff" => json!(client.diff_filings(diff_query(client, args).await?).await?),
        "sec_compare" => json!(client.compare_companies(compare_query(args)?).await?),
        "sec_dcf" => json!(client.dcf_valuation(dcf_query(client, args).await?).await?),
        "sec_verify" => json!(
            client
                .verify_claims(verify_query(client, args).await?)
                .await?
        ),
        "sec_timeline" => json!(
            client
                .company_timeline(timeline_query(client, args).await?)
                .await?
        ),
        "sec_ixbrl" => json!(
            client
                .inline_xbrl_facts(ixbrl_query(client, args).await?)
                .await?
        ),
        "sec_tables" => json!(client.html_tables(table_query(client, args).await?).await?),
        "sec_company_report" => json!(
            client
                .company_reports(company_report_query(client, args).await?)
                .await?
        ),
        "sec_proxy" => json!(
            client
                .proxy_statements(proxy_query(client, args).await?)
                .await?
        ),
        "sec_prospectus" => json!(
            client
                .prospectuses(prospectus_query(client, args).await?)
                .await?
        ),
        "sec_foreign" => json!(
            client
                .foreign_issuer_reports(foreign_query(client, args).await?)
                .await?
        ),
        "sec_fund" => json!(
            client
                .fund_disclosures(fund_query(client, args).await?)
                .await?
        ),
        "sec_search" => json!(search(client, args).await?),
        "sec_section" => json!(client.sections(section_query(client, args).await?).await?),
        "sec_docs" => json!(
            client
                .document_records(document_query(client, args).await?)
                .await?
        ),
        "sec_doc" => json!(
            client
                .document_content(document_read_query(client, args).await?)
                .await?
        ),
        "sec_form4" => json!(
            client
                .form4_transactions(form4_query(client, args).await?)
                .await?
        ),
        "sec_form4_summary" => {
            json!(
                client
                    .form4_reports(form4_query(client, args).await?)
                    .await?
            )
        }
        "sec_8k" => json!(
            client
                .eightk_events(eightk_query(client, args).await?)
                .await?
        ),
        "sec_8k_exhibits" => json!(
            client
                .eightk_exhibits(eightk_exhibit_query(client, args).await?)
                .await?
        ),
        "sec_schedule13" => json!(
            client
                .schedule13_reports(schedule13_query(client, args).await?)
                .await?
        ),
        "sec_13f" => json!(
            client
                .thirteenf_holdings(thirteenf_query(client, args).await?)
                .await?
        ),
        "sec_13f_aggregate" => json!(
            client
                .thirteenf_aggregate_holdings(thirteenf_query(client, args).await?)
                .await?
        ),
        "sec_13f_diff" => json!(
            client
                .thirteenf_diff_holdings(thirteenf_query(client, args).await?)
                .await?
        ),
        "sec_13f_summary" => json!(
            client
                .thirteenf_reports(thirteenf_query(client, args).await?)
                .await?
        ),
        "sec_report" => json!({
            "markdown": client
                .markdown_report(report_kind(args)?, report_query(client, args).await?)
                .await?
        }),
        "sec_parse" => json!(client.parse_form(parse_query(client, args).await?).await?),
        _ => return Err(anyhow!("unknown MCP tool '{name}'")),
    };

    Ok(data)
}

async fn search(client: &SecClient, args: &Value) -> Result<Value> {
    let (filing_query, search_query) = search_inputs(client, args).await?;
    let filings = client.filings(filing_query).await?;
    let mut matches = Vec::new();
    for (filing, text) in client.filing_texts_batch(filings).await? {
        matches.extend(find_matches(&filing, &text, &search_query));
    }
    Ok(json!(matches))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_client() -> SecClient {
        let dir = std::env::temp_dir().join(format!("sec-cli-mcp-test-{}", std::process::id()));
        SecClient::new("test test@example.com".to_string(), Some(dir)).unwrap()
    }

    #[tokio::test]
    async fn handles_ping_and_initialize_instructions() {
        let client = dummy_client();
        let ping = handle_line(
            &client,
            r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
            DEFAULT_MAX_REPLY_BYTES,
        )
        .await
        .unwrap();
        assert_eq!(ping["result"], json!({}));

        let init = handle_line(
            &client,
            r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{}}"#,
            DEFAULT_MAX_REPLY_BYTES,
        )
        .await
        .unwrap();
        assert!(init["result"]["instructions"].as_str().is_some());
    }

    #[tokio::test]
    async fn returns_tool_error_for_unknown_tool_and_method_error_for_unknown_method() {
        let client = dummy_client();
        let bad_tool = handle_line(
            &client,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"does_not_exist","arguments":{}}}"#,
            DEFAULT_MAX_REPLY_BYTES,
        )
        .await
        .unwrap();
        assert_eq!(bad_tool["result"]["isError"], json!(true));

        let bad_method = handle_line(
            &client,
            r#"{"jsonrpc":"2.0","id":4,"method":"unknown/method"}"#,
            DEFAULT_MAX_REPLY_BYTES,
        )
        .await
        .unwrap();
        assert_eq!(bad_method["error"]["code"], json!(-32601));
    }
}
