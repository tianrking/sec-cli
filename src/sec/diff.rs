use std::collections::{BTreeMap, BTreeSet, HashSet};

use anyhow::{Result, bail};
use serde::Serialize;

use crate::sec::{
    client::SecClient,
    models::{
        FilingQuery, FilingRecord, FinancialMetricRecord, HealthScoreQuery, HealthScoreRecord,
        MetricsQuery, SectionQuery,
    },
};

#[derive(Debug, Clone)]
pub struct FilingDiffQuery {
    pub cik: u64,
    pub form: String,
    pub current_accession: Option<String>,
    pub previous_accession: Option<String>,
    pub sections: Vec<String>,
    pub section_limit_bytes: usize,
    pub max_changes_per_section: usize,
    pub include_amends: bool,
    pub sort_by_impact: bool,
    pub min_pct_change: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct FilingDiffReport {
    pub cik: u64,
    pub company: String,
    pub form: String,
    pub status: String,
    pub warnings: Vec<String>,
    pub current: FilingDiffRef,
    pub previous: FilingDiffRef,
    pub section_diffs: Vec<SectionDiffRecord>,
    pub metric_deltas: Vec<MetricDeltaRecord>,
    pub score_deltas: Vec<ScoreDeltaRecord>,
    pub source_urls: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct FilingDiffRef {
    pub accession: String,
    pub filing_date: String,
    pub report_date: Option<String>,
    pub source_url: String,
}

#[derive(Debug, Serialize)]
pub struct SectionDiffRecord {
    pub item: String,
    pub current_title: Option<String>,
    pub previous_title: Option<String>,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub unchanged_count: usize,
    pub current_source_url: Option<String>,
    pub previous_source_url: Option<String>,
    pub changes: Vec<ParagraphChange>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ParagraphChange {
    pub kind: String,
    pub similarity: Option<f64>,
    pub current_excerpt: Option<String>,
    pub previous_excerpt: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct MetricDeltaRecord {
    pub metric: String,
    pub category: String,
    pub unit: String,
    pub current_period_end: Option<String>,
    pub previous_period_end: Option<String>,
    pub current_value: Option<f64>,
    pub previous_value: Option<f64>,
    pub abs_change: Option<f64>,
    pub pct_change: Option<f64>,
    pub source_urls: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ScoreDeltaRecord {
    pub score_name: String,
    pub current_period_end: Option<String>,
    pub previous_period_end: Option<String>,
    pub current_score: Option<f64>,
    pub previous_score: Option<f64>,
    pub abs_change: Option<f64>,
    pub current_rating: Option<String>,
    pub previous_rating: Option<String>,
    pub source_urls: Vec<String>,
}

impl SecClient {
    pub async fn diff_filings(&self, query: FilingDiffQuery) -> Result<FilingDiffReport> {
        let filings = self
            .filings(FilingQuery {
                cik: query.cik,
                form: Some(query.form.clone()),
                latest: 20,
                from: None,
                to: None,
                include_amends: query.include_amends,
            })
            .await?;

        let (current, previous) = select_pair(
            &filings,
            query.current_accession.as_deref(),
            query.previous_accession.as_deref(),
        )?;

        let mut warnings = Vec::new();
        let mut urls = BTreeSet::new();
        urls.insert(current.source_url.clone());
        urls.insert(previous.source_url.clone());

        let sections = if query.sections.is_empty() {
            vec!["risk-factors".to_string(), "mda".to_string()]
        } else {
            query.sections.clone()
        };

        let mut section_diffs = Vec::new();
        for item in &sections {
            let (cur_res, prev_res) = tokio::join!(
                self.sections(SectionQuery {
                    cik: query.cik,
                    form: Some(query.form.clone()),
                    latest: 20,
                    include_amends: query.include_amends,
                    accession: Some(current.accession.clone()),
                    item: item.clone(),
                    limit_bytes: Some(query.section_limit_bytes),
                }),
                self.sections(SectionQuery {
                    cik: query.cik,
                    form: Some(query.form.clone()),
                    latest: 20,
                    include_amends: query.include_amends,
                    accession: Some(previous.accession.clone()),
                    item: item.clone(),
                    limit_bytes: Some(query.section_limit_bytes),
                })
            );

            let cur_sec = match cur_res {
                Ok(mut rows) => rows.pop(),
                Err(error) => {
                    warnings.push(format!("current section '{item}' failed: {error}"));
                    None
                }
            };
            let prev_sec = match prev_res {
                Ok(mut rows) => rows.pop(),
                Err(error) => {
                    warnings.push(format!("previous section '{item}' failed: {error}"));
                    None
                }
            };

            if cur_sec.is_none() || prev_sec.is_none() {
                warnings.push(format!(
                    "section '{item}' missing in one of the compared filings"
                ));
            }
            if let Some(sec) = &cur_sec {
                urls.insert(sec.source_url.clone());
            }
            if let Some(sec) = &prev_sec {
                urls.insert(sec.source_url.clone());
            }

            let mut sec_diff = diff_section_text(
                item,
                cur_sec.as_ref().map(|s| s.title.clone()),
                prev_sec.as_ref().map(|s| s.title.clone()),
                cur_sec.as_ref().map(|s| s.content.as_str()).unwrap_or(""),
                prev_sec.as_ref().map(|s| s.content.as_str()).unwrap_or(""),
                cur_sec.as_ref().map(|s| s.source_url.clone()),
                prev_sec.as_ref().map(|s| s.source_url.clone()),
                if query.sort_by_impact {
                    query.max_changes_per_section.max(1000)
                } else {
                    query.max_changes_per_section
                },
            );
            if query.sort_by_impact {
                rank_changes_by_impact(&mut sec_diff.changes);
                sec_diff
                    .changes
                    .truncate(query.max_changes_per_section.max(1));
            }
            section_diffs.push(sec_diff);
        }

        let metrics_form = crate::sec::agent::metrics_form_for_filing_form(&query.form);
        let (metrics_res, scores_res) = tokio::join!(
            self.financial_metrics(MetricsQuery {
                cik: query.cik,
                form: metrics_form.clone(),
                unit: None,
                latest: 2,
            }),
            self.health_scores(HealthScoreQuery {
                cik: query.cik,
                form: metrics_form,
                unit: None,
                latest: 2,
            })
        );

        let mut metric_deltas = match metrics_res {
            Ok(records) => {
                for record in &records {
                    urls.extend(record.source_urls.iter().cloned());
                }
                compute_metric_deltas(&records)
            }
            Err(error) => {
                warnings.push(format!("metrics delta calculation failed: {error}"));
                Vec::new()
            }
        };
        if let Some(min_pct) = query.min_pct_change {
            metric_deltas.retain(|d| d.pct_change.is_some_and(|pct| pct.abs() >= min_pct.abs()));
        }
        if query.sort_by_impact {
            metric_deltas.sort_by(|a, b| {
                b.pct_change
                    .map(f64::abs)
                    .unwrap_or(-1.0)
                    .partial_cmp(&a.pct_change.map(f64::abs).unwrap_or(-1.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
        let score_deltas = match scores_res {
            Ok(records) => {
                for record in &records {
                    urls.extend(record.source_urls.iter().cloned());
                }
                compute_score_deltas(&records)
            }
            Err(error) => {
                warnings.push(format!("score delta calculation failed: {error}"));
                Vec::new()
            }
        };

        let status = if warnings.is_empty() {
            "complete"
        } else {
            "partial"
        }
        .to_string();

        Ok(FilingDiffReport {
            cik: query.cik,
            company: current.company.clone(),
            form: query.form,
            status,
            warnings,
            current: FilingDiffRef {
                accession: current.accession.clone(),
                filing_date: current.filing_date.clone(),
                report_date: current.report_date.clone(),
                source_url: current.source_url.clone(),
            },
            previous: FilingDiffRef {
                accession: previous.accession.clone(),
                filing_date: previous.filing_date.clone(),
                report_date: previous.report_date.clone(),
                source_url: previous.source_url.clone(),
            },
            section_diffs,
            metric_deltas,
            score_deltas,
            source_urls: urls.into_iter().collect(),
        })
    }
}

fn select_pair<'a>(
    filings: &'a [FilingRecord],
    current_acc: Option<&str>,
    previous_acc: Option<&str>,
) -> Result<(&'a FilingRecord, &'a FilingRecord)> {
    if filings.len() < 2 {
        bail!(
            "need at least 2 filings to compute a diff (found {})",
            filings.len()
        );
    }
    let current = match current_acc {
        Some(acc) => filings.iter().find(|f| f.accession == acc).ok_or_else(|| {
            anyhow::anyhow!("current accession '{acc}' not found in recent filings")
        })?,
        None => &filings[0],
    };
    let previous = match previous_acc {
        Some(acc) => filings.iter().find(|f| f.accession == acc).ok_or_else(|| {
            anyhow::anyhow!("previous accession '{acc}' not found in recent filings")
        })?,
        None => filings
            .iter()
            .find(|f| f.accession != current.accession)
            .ok_or_else(|| anyhow::anyhow!("could not find a distinct previous filing"))?,
    };
    Ok((current, previous))
}

#[allow(clippy::too_many_arguments)]
pub fn diff_section_text(
    item: &str,
    current_title: Option<String>,
    previous_title: Option<String>,
    current_text: &str,
    previous_text: &str,
    current_source_url: Option<String>,
    previous_source_url: Option<String>,
    max_changes: usize,
) -> SectionDiffRecord {
    let cur_paras = split_paragraphs(current_text);
    let prev_paras = split_paragraphs(previous_text);

    let prev_norm_set: HashSet<String> = prev_paras.iter().map(|p| normalize_para(p)).collect();
    let cur_norm_set: HashSet<String> = cur_paras.iter().map(|p| normalize_para(p)).collect();

    let mut unchanged_count = 0usize;
    let mut unmatched_cur = Vec::new();
    for para in &cur_paras {
        if prev_norm_set.contains(&normalize_para(para)) {
            unchanged_count += 1;
        } else {
            unmatched_cur.push(para);
        }
    }
    let unmatched_prev: Vec<&String> = prev_paras
        .iter()
        .filter(|para| !cur_norm_set.contains(&normalize_para(para)))
        .collect();

    let mut used_prev = vec![false; unmatched_prev.len()];
    let mut added = Vec::new();
    let mut modified = Vec::new();

    for cur in unmatched_cur {
        let cur_tokens = tokenize(cur);
        let mut best: Option<(usize, f64)> = None;
        for (idx, prev) in unmatched_prev.iter().enumerate() {
            if used_prev[idx] {
                continue;
            }
            let sim = jaccard(&cur_tokens, &tokenize(prev));
            if sim >= 0.40 && best.is_none_or(|(_, best_sim)| sim > best_sim) {
                best = Some((idx, sim));
            }
        }
        if let Some((idx, sim)) = best {
            used_prev[idx] = true;
            modified.push(ParagraphChange {
                kind: "modified".to_string(),
                similarity: Some((sim * 1000.0).round() / 1000.0),
                current_excerpt: Some(clip_excerpt(cur, 420)),
                previous_excerpt: Some(clip_excerpt(unmatched_prev[idx], 420)),
            });
        } else {
            added.push(ParagraphChange {
                kind: "added".to_string(),
                similarity: None,
                current_excerpt: Some(clip_excerpt(cur, 420)),
                previous_excerpt: None,
            });
        }
    }

    let removed: Vec<ParagraphChange> = unmatched_prev
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used_prev[*idx])
        .map(|(_, prev)| ParagraphChange {
            kind: "removed".to_string(),
            similarity: None,
            current_excerpt: None,
            previous_excerpt: Some(clip_excerpt(prev, 420)),
        })
        .collect();

    let added_count = added.len();
    let removed_count = removed.len();
    let modified_count = modified.len();

    let mut changes = Vec::new();
    changes.extend(added);
    changes.extend(removed);
    changes.extend(modified);
    changes.truncate(max_changes.max(1));

    SectionDiffRecord {
        item: item.to_string(),
        current_title,
        previous_title,
        added_count,
        removed_count,
        modified_count,
        unchanged_count,
        current_source_url,
        previous_source_url,
        changes,
    }
}

pub fn compute_metric_deltas(records: &[FinancialMetricRecord]) -> Vec<MetricDeltaRecord> {
    let mut by_metric: BTreeMap<&str, Vec<&FinancialMetricRecord>> = BTreeMap::new();
    for record in records {
        by_metric
            .entry(record.metric.as_str())
            .or_default()
            .push(record);
    }

    let mut deltas = Vec::new();
    for (metric, mut entries) in by_metric {
        entries.sort_by(|a, b| b.period_end.cmp(&a.period_end));
        if entries.len() < 2 {
            continue;
        }
        let cur = entries[0];
        let prev = entries[1];
        let abs_change = match (cur.value, prev.value) {
            (Some(c), Some(p)) => Some(c - p),
            _ => None,
        };
        let pct_change = match (cur.value, prev.value) {
            (Some(c), Some(p)) if p.abs() > f64::EPSILON => Some((c - p) / p.abs()),
            _ => None,
        };
        let mut urls = BTreeSet::new();
        urls.extend(cur.source_urls.iter().cloned());
        urls.extend(prev.source_urls.iter().cloned());

        deltas.push(MetricDeltaRecord {
            metric: metric.to_string(),
            category: cur.category.clone(),
            unit: cur.unit.clone(),
            current_period_end: cur.period_end.clone(),
            previous_period_end: prev.period_end.clone(),
            current_value: cur.value,
            previous_value: prev.value,
            abs_change,
            pct_change,
            source_urls: urls.into_iter().collect(),
        });
    }
    deltas
}

pub fn compute_score_deltas(records: &[HealthScoreRecord]) -> Vec<ScoreDeltaRecord> {
    let mut by_score: BTreeMap<&str, Vec<&HealthScoreRecord>> = BTreeMap::new();
    for record in records {
        by_score
            .entry(record.score_name.as_str())
            .or_default()
            .push(record);
    }

    let mut deltas = Vec::new();
    for (score_name, mut entries) in by_score {
        entries.sort_by(|a, b| b.period_end.cmp(&a.period_end));
        if entries.len() < 2 {
            continue;
        }
        let cur = entries[0];
        let prev = entries[1];
        let abs_change = match (cur.score, prev.score) {
            (Some(c), Some(p)) => Some(c - p),
            _ => None,
        };
        let mut urls = BTreeSet::new();
        urls.extend(cur.source_urls.iter().cloned());
        urls.extend(prev.source_urls.iter().cloned());

        deltas.push(ScoreDeltaRecord {
            score_name: score_name.to_string(),
            current_period_end: cur.period_end.clone(),
            previous_period_end: prev.period_end.clone(),
            current_score: cur.score,
            previous_score: prev.score,
            abs_change,
            current_rating: Some(cur.rating.clone()),
            previous_rating: Some(prev.rating.clone()),
            source_urls: urls.into_iter().collect(),
        });
    }
    deltas
}

fn rank_changes_by_impact(changes: &mut [ParagraphChange]) {
    changes.sort_by(|a, b| {
        impact_score(b)
            .cmp(&impact_score(a))
            .then_with(|| kind_rank(&a.kind).cmp(&kind_rank(&b.kind)))
    });
}

fn kind_rank(kind: &str) -> u8 {
    match kind {
        "added" => 0,
        "removed" => 1,
        _ => 2,
    }
}

fn impact_score(change: &ParagraphChange) -> usize {
    const HIGH_SIGNAL_TERMS: &[&str] = &[
        "export",
        "tariff",
        "sanction",
        "restriction",
        "china",
        "litigation",
        "lawsuit",
        "antitrust",
        "regulatory",
        "cybersecurity",
        "breach",
        "impairment",
        "restructur",
        "supply chain",
        "shortage",
        "blackwell",
        "gross margin",
        "operating margin",
        "cash flow",
        "guidance",
        "material adverse",
        "debt",
        "default",
        "bankrupt",
        "investigation",
    ];
    let text = format!(
        "{} {}",
        change.current_excerpt.as_deref().unwrap_or(""),
        change.previous_excerpt.as_deref().unwrap_or("")
    )
    .to_ascii_lowercase();
    let keyword_hits = HIGH_SIGNAL_TERMS
        .iter()
        .filter(|term| text.contains(**term))
        .count();
    let kind_bonus = if change.kind == "added" { 1 } else { 0 };
    keyword_hits * 3 + kind_bonus
}

fn split_paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if current.len() >= 40 {
                out.push(current.trim().to_string());
            }
            current.clear();
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(trimmed);
        }
    }
    if current.len() >= 40 {
        out.push(current.trim().to_string());
    }

    // SEC primary HTML flattened by `plain_text()` often produces a single giant
    // paragraph; fall back to sentence boundaries so diffs stay granular and readable.
    if out.len() <= 2 && text.len() > 800 {
        let sentences = split_sentences(text);
        if sentences.len() > out.len() {
            return sentences;
        }
    }
    out
}

fn split_sentences(text: &str) -> Vec<String> {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    let mut start = 0usize;
    let bytes = normalized.as_bytes();
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        let is_end = matches!(bytes[i], b'.' | b'?' | b'!');
        let next_space = bytes[i + 1] == b' ';
        let next_upper = bytes[i + 2].is_ascii_uppercase() || bytes[i + 2] == b'"';
        if is_end && next_space && next_upper {
            let candidate = normalized[start..=i].trim();
            if candidate.len() >= 40 {
                let ends_abbrev = candidate.ends_with("U.S.")
                    || candidate.ends_with("Inc.")
                    || candidate.ends_with("Corp.")
                    || candidate.ends_with("No.")
                    || candidate.ends_with("e.g.")
                    || candidate.ends_with("i.e.")
                    || candidate.ends_with("Sec.");
                if !ends_abbrev {
                    out.push(candidate.to_string());
                    start = i + 2;
                }
            }
        }
        i += 1;
    }
    if start < normalized.len() {
        let tail = normalized[start..].trim();
        if tail.len() >= 40 {
            out.push(tail.to_string());
        }
    }
    out
}

fn normalize_para(text: &str) -> String {
    text.to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn tokenize(text: &str) -> HashSet<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|tok| tok.len() >= 2)
        .map(str::to_string)
        .collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    if union == 0.0 { 0.0 } else { inter / union }
}

fn clip_excerpt(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_added_removed_modified_and_unchanged_paragraphs() {
        let previous = "\
Supply chain disruptions in Asia could materially impact our manufacturing capacity and delivery schedules for customers worldwide.

We rely on legacy third-party licensing arrangements for certain legacy datacenter products sold prior to fiscal year 2020.

Our headquarters remain in Santa Clara California and we employ thousands of engineers focused on accelerated computing.";

        let current = "\
Export control restrictions on advanced AI accelerators could materially restrict our sales to certain foreign customers and reduce revenue.

Supply chain disruptions in Asia and Europe could materially impact our manufacturing capacity and delivery schedules for customers worldwide.

Our headquarters remain in Santa Clara California and we employ thousands of engineers focused on accelerated computing.";

        let diff = diff_section_text(
            "risk-factors",
            Some("Risk Factors".to_string()),
            Some("Risk Factors".to_string()),
            current,
            previous,
            Some("https://sec.gov/cur".to_string()),
            Some("https://sec.gov/prev".to_string()),
            20,
        );

        assert_eq!(diff.unchanged_count, 1);
        assert_eq!(diff.modified_count, 1);
        assert_eq!(diff.added_count, 1);
        assert_eq!(diff.removed_count, 1);
        assert!(diff.changes.iter().any(|c| c.kind == "added"));
        assert!(diff.changes.iter().any(|c| c.kind == "removed"));
        assert!(
            diff.changes
                .iter()
                .any(|c| c.kind == "modified" && c.similarity.unwrap() >= 0.4)
        );
    }

    #[test]
    fn splits_single_line_flattened_html_into_sentences() {
        let filler = "We design and manufacture accelerated computing platforms for global enterprise data center customers worldwide. ";
        let previous = format!(
            "{}{}Legacy channel inventories may fluctuate seasonally across geographic regions.",
            filler.repeat(8),
            "Export rules remained unchanged during fiscal 2025 for our standard products. "
        );
        let current = format!(
            "{}{}Legacy channel inventories may fluctuate seasonally across geographic regions.",
            filler.repeat(8),
            "Expanded export licensing rules restricted shipments of advanced AI GPUs to specific countries. "
        );

        let diff = diff_section_text(
            "risk-factors",
            None,
            None,
            &current,
            &previous,
            None,
            None,
            10,
        );
        assert!(diff.unchanged_count >= 1);
        assert!(diff.added_count + diff.modified_count >= 1);
    }
}
