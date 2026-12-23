use serde::Deserialize;
use serde_json::{Value, json};

pub const PROTOCOL_VERSION: &str = "2025-06-18";
pub const DEFAULT_MAX_REPLY_BYTES: usize = 32_768;

pub const SERVER_INSTRUCTIONS: &str = "\
sec-cli is a read-only SEC EDGAR filings and financial evidence engine. \
Prefer sec_agent_pack first for broad company research, then drill into specific filings with \
sec_diff, sec_compare, sec_dcf, sec_verify, sec_section, sec_xbrl_calc, sec_13f_diff, or sec_search. \
Always cite exact accession numbers, filing dates, fact_id (when present), and source_url in answers. \
Distinguish observed SEC facts from computed ratios and assumed DCF inputs. \
Tool failures return isError: true with a descriptive message so you can adjust parameters and retry. \
Responses respect max_reply_bytes (default 32768); if truncated is true, narrow your query \
(smaller latest, limit_bytes, or a specific item/concept) or pass a larger max_reply_bytes.";

#[derive(Debug, Deserialize)]
pub struct RpcRequest {
    pub id: Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

pub fn initialize_result() -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": {
            "tools": {
                "listChanged": false
            }
        },
        "serverInfo": {
            "name": "sec-cli",
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": SERVER_INSTRUCTIONS
    })
}

pub fn success_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

pub fn error_response(id: Option<Value>, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into()
        }
    })
}

pub fn tool_success(data: Value, max_reply_bytes: usize) -> Value {
    let budget = max_reply_bytes.max(1024);
    let full_text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| data.to_string());
    let total_bytes = full_text.len();

    if total_bytes <= budget {
        return json!({
            "content": [
                {
                    "type": "text",
                    "text": full_text
                }
            ],
            "structuredContent": data,
            "isError": false
        });
    }

    let preview_budget = budget.saturating_sub(256).max(256);
    let shown = truncate_utf8(&full_text, preview_budget);
    let shown_bytes = shown.len();
    let envelope = json!({
        "truncated": true,
        "total_bytes": total_bytes,
        "shown_bytes": shown_bytes,
        "max_reply_bytes": budget,
        "hint": "Output exceeded max_reply_bytes. Narrow the query (lower latest/limit/limit_bytes, specify an item or concept) or pass a larger max_reply_bytes.",
        "preview": shown
    });

    json!({
        "content": [
            {
                "type": "text",
                "text": serde_json::to_string_pretty(&envelope).unwrap_or_else(|_| envelope.to_string())
            }
        ],
        "structuredContent": envelope,
        "isError": false
    })
}

pub fn tool_error(message: impl Into<String>) -> Value {
    let text = message.into();
    json!({
        "content": [
            {
                "type": "text",
                "text": text
            }
        ],
        "isError": true
    })
}

pub fn truncate_utf8(input: &str, max_bytes: usize) -> &str {
    if input.len() <= max_bytes {
        return input;
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_includes_instructions() {
        let init = initialize_result();
        let instructions = init
            .get("instructions")
            .and_then(Value::as_str)
            .expect("instructions must be present");
        assert!(instructions.contains("accession"));
        assert!(instructions.contains("source_url"));
        assert!(instructions.contains("max_reply_bytes"));
    }

    #[test]
    fn tool_success_truncates_utf8_safely() {
        let payload = json!({ "text": "🚀".repeat(500) });
        let result = tool_success(payload, 1024);
        assert_eq!(result.get("isError"), Some(&json!(false)));
        let structured = result.get("structuredContent").unwrap();
        assert_eq!(structured.get("truncated"), Some(&json!(true)));
        assert!(
            structured["total_bytes"].as_u64().unwrap()
                > structured["shown_bytes"].as_u64().unwrap()
        );
    }

    #[test]
    fn tool_error_sets_is_error_flag() {
        let result = tool_error("missing ticker");
        assert_eq!(result.get("isError"), Some(&json!(true)));
        assert_eq!(result["content"][0]["text"], json!("missing ticker"));
    }
}
