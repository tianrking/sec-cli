use std::collections::BTreeSet;

use anyhow::Result;
use serde_json::json;
use tokio::task::JoinSet;

use crate::sec::{
    client::SecClient,
    models::{
        AgentPackQuery, AgentPackRecord, FilingQuery, HealthScoreQuery, MetricsQuery, SectionQuery,
        records::AgentNextCall,
    },
};

impl SecClient {
    pub async fn agent_pack(&self, query: AgentPackQuery) -> Result<AgentPackRecord> {
        let mut warnings = Vec::new();
        let filings = self
            .filings(FilingQuery {
                cik: query.cik,
                form: Some(query.form.clone()),
                latest: query.latest,
                from: None,
                to: None,
                include_amends: false,
            })
            .await?;

        if filings.is_empty() {
            warnings.push(format!(
                "no '{}' filings found for CIK {}",
                query.form, query.cik
            ));
        }

        // Fetch requested sections concurrently, preserving partial success.
        let mut section_tasks = JoinSet::new();
        for (idx, item) in query.sections.iter().cloned().enumerate() {
            let client = self.clone();
            let form = query.form.clone();
            let cik = query.cik;
            let latest = query.latest;
            let limit_bytes = query.section_limit_bytes;
            section_tasks.spawn(async move {
                let res = client
                    .sections(SectionQuery {
                        cik,
                        form: Some(form),
                        latest,
                        include_amends: false,
                        accession: None,
                        item: item.clone(),
                        limit_bytes,
                    })
                    .await;
                (idx, item, res)
            });
        }

        let mut indexed_sections = Vec::new();
        while let Some(joined) = section_tasks.join_next().await {
            match joined {
                Ok((idx, item, Ok(records))) => {
                    if records.is_empty() {
                        warnings.push(format!("section '{item}' returned no matches"));
                    }
                    indexed_sections.push((idx, records));
                }
                Ok((_, item, Err(error))) => {
                    warnings.push(format!("section '{item}' failed: {error}"));
                }
                Err(join_error) => {
                    warnings.push(format!("section fetch task failed: {join_error}"));
                }
            }
        }
        indexed_sections.sort_by_key(|(idx, _)| *idx);
        let sections = indexed_sections
            .into_iter()
            .flat_map(|(_, records)| records)
            .collect::<Vec<_>>();

        let metrics_form = metrics_form_for_filing_form(&query.form);
        let (metrics_res, scores_res) = tokio::join!(
            self.financial_metrics(MetricsQuery {
                cik: query.cik,
                form: metrics_form.clone(),
                unit: None,
                latest: query.metrics_latest,
            }),
            self.health_scores(HealthScoreQuery {
                cik: query.cik,
                form: metrics_form.clone(),
                unit: None,
                latest: 1,
            })
        );

        let metrics = match metrics_res {
            Ok(records) => {
                if records.is_empty() {
                    warnings.push(format!(
                        "no financial metrics available for form filter {:?}",
                        metrics_form
                    ));
                }
                records
            }
            Err(error) => {
                warnings.push(format!("metrics fetch failed: {error}"));
                Vec::new()
            }
        };
        let scores = match scores_res {
            Ok(records) => {
                if records.is_empty() {
                    warnings.push(format!(
                        "no health scores available for form filter {:?}",
                        metrics_form
                    ));
                }
                records
            }
            Err(error) => {
                warnings.push(format!("scores fetch failed: {error}"));
                Vec::new()
            }
        };

        let status = if warnings.is_empty() {
            "complete"
        } else {
            "partial"
        }
        .to_string();
        let period = period_label_for_form(&query.form);
        let source_urls = source_urls(&filings, &sections, &metrics, &scores);

        let next_commands = vec![
            format!(
                "sec diff --cik {} --form {} --sections {}",
                query.cik,
                query.form,
                query.sections.join(",")
            ),
            format!("sec dcf --cik {}", query.cik),
            format!(
                "sec archive --cik {} --form {} --latest {} --primary-only --out-dir ./archives/{}",
                query.cik, query.form, query.latest, query.cik
            ),
            format!(
                "sec export --kind metrics --cik {} --period {} --latest {} --format parquet --out metrics.parquet",
                query.cik, period, query.metrics_latest
            ),
            format!(
                "sec report --cik {} --kind financial --latest {}",
                query.cik, query.latest
            ),
        ];

        let next_calls = vec![
            AgentNextCall {
                tool: "sec_diff".to_string(),
                arguments: json!({
                    "cik": query.cik,
                    "form": query.form,
                    "sections": query.sections
                }),
                reason: "Compare the latest two filings for added/removed/modified narrative paragraphs and metric deltas.".to_string(),
            },
            AgentNextCall {
                tool: "sec_dcf".to_string(),
                arguments: json!({ "cik": query.cik }),
                reason: "Run a deterministic DCF valuation seeded from observed SEC free cash flow and balance sheet facts.".to_string(),
            },
            AgentNextCall {
                tool: "sec_verify".to_string(),
                arguments: json!({
                    "cik": query.cik,
                    "period": period,
                    "text": "<paste draft summary with numbers to verify>"
                }),
                reason: "Verify drafted numeric claims against SEC-derived metrics before answering.".to_string(),
            },
        ];

        Ok(AgentPackRecord {
            cik: query.cik,
            form: query.form,
            latest: query.latest,
            status,
            warnings,
            sections_requested: query.sections,
            filing_count: filings.len(),
            section_count: sections.len(),
            metric_count: metrics.len(),
            score_count: scores.len(),
            filings,
            sections,
            metrics,
            scores,
            source_urls,
            next_commands,
            next_calls,
        })
    }
}

pub(crate) fn metrics_form_for_filing_form(form: &str) -> Option<String> {
    let normalized = form.trim().to_ascii_uppercase();
    match normalized.as_str() {
        "10-K" | "10-K/A" => Some("10-K".to_string()),
        "10-Q" | "10-Q/A" => Some("10-Q".to_string()),
        "20-F" | "20-F/A" => Some("20-F".to_string()),
        "40-F" | "40-F/A" => Some("40-F".to_string()),
        _ => Some("10-K".to_string()),
    }
}

fn period_label_for_form(form: &str) -> &'static str {
    let normalized = form.trim().to_ascii_uppercase();
    if normalized.starts_with("10-Q") {
        "quarterly"
    } else {
        "annual"
    }
}

fn source_urls(
    filings: &[crate::sec::models::FilingRecord],
    sections: &[crate::sec::models::SectionRecord],
    metrics: &[crate::sec::models::FinancialMetricRecord],
    scores: &[crate::sec::models::HealthScoreRecord],
) -> Vec<String> {
    let mut urls = BTreeSet::new();
    urls.extend(filings.iter().map(|record| record.source_url.clone()));
    urls.extend(sections.iter().map(|record| record.source_url.clone()));
    urls.extend(
        metrics
            .iter()
            .flat_map(|record| record.source_urls.iter().cloned()),
    );
    urls.extend(
        scores
            .iter()
            .flat_map(|record| record.source_urls.iter().cloned()),
    );
    urls.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_urls_are_unique_and_sorted() {
        let filing = crate::sec::models::FilingRecord {
            accession: "a".to_string(),
            cik: 1,
            company: "A".to_string(),
            form: "10-K".to_string(),
            filing_date: "2026-01-01".to_string(),
            report_date: None,
            primary_document: None,
            primary_doc_description: None,
            is_xbrl: None,
            is_inline_xbrl: None,
            source_url: "https://b.test".to_string(),
            text_url: "https://text.test".to_string(),
        };

        assert_eq!(
            source_urls(&[filing], &[], &[], &[]),
            vec!["https://b.test".to_string()]
        );
    }

    #[test]
    fn honors_10q_and_10k_metrics_form_filter() {
        assert_eq!(
            metrics_form_for_filing_form("10-Q").as_deref(),
            Some("10-Q")
        );
        assert_eq!(
            metrics_form_for_filing_form("10-q/a").as_deref(),
            Some("10-Q")
        );
        assert_eq!(
            metrics_form_for_filing_form("10-K").as_deref(),
            Some("10-K")
        );
        assert_eq!(period_label_for_form("10-Q"), "quarterly");
        assert_eq!(period_label_for_form("10-K"), "annual");
    }
}
