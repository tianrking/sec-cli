use std::fmt::Write as _;

use crate::sec::{
    compare::CompareReport,
    diff::FilingDiffReport,
    finance::{DcfReport, VerifyReport},
    timeline::TimelineReport,
};

pub fn render_compare_table(report: &CompareReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Status: {} | Form: {} | Companies: {}",
        report.status,
        report.period_form.as_deref().unwrap_or("all"),
        report.company_count
    );
    let _ = writeln!(out);

    let cols = if report.metrics_requested.is_empty() {
        vec![
            "revenue_growth".to_string(),
            "gross_margin".to_string(),
            "operating_margin".to_string(),
            "free_cash_flow".to_string(),
            "roic".to_string(),
        ]
    } else {
        report.metrics_requested.clone()
    };

    let mut header = vec![
        "TICKER".to_string(),
        "PERIOD".to_string(),
        "STATUS".to_string(),
    ];
    header.extend(cols.iter().map(|c| short_metric_label(c)));
    header.push("F-SCORE".to_string());

    push_md_row(&mut out, &header);
    push_md_sep(&mut out, header.len());

    for company in &report.companies {
        let mut row = vec![
            company.ticker.clone(),
            company
                .period_end
                .clone()
                .unwrap_or_else(|| "-".to_string()),
            company.status.clone(),
        ];
        for col in &cols {
            let val = company
                .metrics
                .iter()
                .find(|m| m.metric.eq_ignore_ascii_case(col))
                .map(|m| match (m.unit.as_str(), m.value) {
                    ("USD", Some(v)) => fmt_usd_compact(v),
                    _ => m.display_value.clone().unwrap_or_else(|| "-".to_string()),
                })
                .unwrap_or_else(|| "-".to_string());
            row.push(val);
        }
        let fscore = company
            .scores
            .iter()
            .find(|s| s.score_name == "piotroski_f_score")
            .and_then(|s| s.score)
            .map(|s| format!("{s:.0}/9"))
            .unwrap_or_else(|| "-".to_string());
        row.push(fscore);
        push_md_row(&mut out, &row);
    }

    if let Some(first_url) = report.companies.iter().find_map(|c| c.source_urls.first()) {
        let _ = writeln!(out, "\nSources: {}", first_url);
    }
    out
}

pub fn render_diff_table(report: &FilingDiffReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "### {} ({}) — {} vs {}",
        report.company, report.form, report.current.accession, report.previous.accession
    );
    let _ = writeln!(
        out,
        "Status: {} | Current: {} | Previous: {} | Metric deltas: {} | Score deltas: {}",
        report.status,
        report.current.filing_date,
        report.previous.filing_date,
        report.metric_deltas.len(),
        report.score_deltas.len()
    );
    if !report.warnings.is_empty() {
        let _ = writeln!(out, "Warnings: {}", report.warnings.join("; "));
    }

    if !report.section_diffs.is_empty() {
        let _ = writeln!(out, "\n#### Narrative Changes");
        push_md_row(
            &mut out,
            &[
                "SECTION".to_string(),
                "ADDED".to_string(),
                "REMOVED".to_string(),
                "MODIFIED".to_string(),
                "UNCHANGED".to_string(),
            ],
        );
        push_md_sep(&mut out, 5);
        for sec in &report.section_diffs {
            push_md_row(
                &mut out,
                &[
                    sec.item.clone(),
                    format!("+{}", sec.added_count),
                    format!("-{}", sec.removed_count),
                    format!("~{}", sec.modified_count),
                    format!("={}", sec.unchanged_count),
                ],
            );
        }
        for sec in &report.section_diffs {
            let highlights = sec.changes.iter().take(3).collect::<Vec<_>>();
            if !highlights.is_empty() {
                let _ = writeln!(out, "\nHighlights ({}):", sec.item);
                for ch in highlights {
                    let sym = match ch.kind.as_str() {
                        "added" => "+",
                        "removed" => "-",
                        _ => "~",
                    };
                    let excerpt = ch
                        .current_excerpt
                        .as_deref()
                        .or(ch.previous_excerpt.as_deref())
                        .unwrap_or("");
                    let _ = writeln!(out, "- `{sym}` {}", clip_line(excerpt, 140));
                }
            }
        }
    }

    if !report.metric_deltas.is_empty() {
        let _ = writeln!(
            out,
            "\n#### Metric Deltas (top {})",
            report.metric_deltas.len().min(15)
        );
        push_md_row(
            &mut out,
            &[
                "METRIC".to_string(),
                "CURRENT".to_string(),
                "PREVIOUS".to_string(),
                "PCT CHANGE".to_string(),
            ],
        );
        push_md_sep(&mut out, 4);
        for delta in report.metric_deltas.iter().take(15) {
            let cur = format_metric_val(delta.current_value, &delta.unit);
            let prev = format_metric_val(delta.previous_value, &delta.unit);
            let pct = delta
                .pct_change
                .map(|p| format!("{:+.2}%", p * 100.0))
                .unwrap_or_else(|| "-".to_string());
            push_md_row(&mut out, &[delta.metric.clone(), cur, prev, pct]);
        }
    }

    let _ = writeln!(out, "\nCurrent URL: {}", report.current.source_url);
    let _ = writeln!(out, "Previous URL: {}", report.previous.source_url);
    out
}

pub fn render_dcf_table(report: &DcfReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "### DCF Valuation — {} (period_end: {})",
        report.company.as_deref().unwrap_or("Unknown"),
        report.period_end.as_deref().unwrap_or("-")
    );
    let _ = writeln!(out, "\n#### Inputs & Provenance");
    push_md_row(
        &mut out,
        &[
            "INPUT".to_string(),
            "VALUE".to_string(),
            "PROVENANCE".to_string(),
            "SOURCE / NOTE".to_string(),
        ],
    );
    push_md_sep(&mut out, 4);
    for inp in &report.inputs {
        let val = match inp.unit.as_str() {
            "USD" => fmt_usd_compact(inp.value),
            "shares" => format!("{:.2}B", inp.value / 1e9),
            "ratio" => format!("{:.2}%", inp.value * 100.0),
            _ => format!("{:.2}", inp.value),
        };
        let src = inp
            .accession
            .as_deref()
            .or(inp.note.as_deref())
            .unwrap_or("-")
            .to_string();
        push_md_row(
            &mut out,
            &[
                inp.name.clone(),
                val,
                inp.provenance.to_ascii_uppercase(),
                src,
            ],
        );
    }

    let _ = writeln!(out, "\n#### Valuation Summary");
    push_md_row(
        &mut out,
        &[
            "PV EXPLICIT FCF".to_string(),
            "PV TERMINAL VALUE".to_string(),
            "ENTERPRISE VALUE".to_string(),
            "EQUITY VALUE".to_string(),
            "IMPLIED PRICE".to_string(),
        ],
    );
    push_md_sep(&mut out, 5);
    push_md_row(
        &mut out,
        &[
            fmt_usd_compact(report.pv_explicit_fcf),
            fmt_usd_compact(report.pv_terminal_value),
            fmt_usd_compact(report.enterprise_value),
            report
                .equity_value
                .map(fmt_usd_compact)
                .unwrap_or_else(|| "-".to_string()),
            report
                .implied_share_price
                .map(|p| format!("${p:.2}"))
                .unwrap_or_else(|| "-".to_string()),
        ],
    );

    if report.sensitivity.len() == 9 {
        let _ = writeln!(out, "\n#### 3x3 Sensitivity (Implied Share Price / EV)");
        let tgs = [
            report.sensitivity[0].terminal_growth,
            report.sensitivity[1].terminal_growth,
            report.sensitivity[2].terminal_growth,
        ];
        push_md_row(
            &mut out,
            &[
                "WACC \\ g".to_string(),
                format!("{:.2}%", tgs[0] * 100.0),
                format!("{:.2}%", tgs[1] * 100.0),
                format!("{:.2}%", tgs[2] * 100.0),
            ],
        );
        push_md_sep(&mut out, 4);
        for row_idx in 0..3 {
            let dr = report.sensitivity[row_idx * 3].discount_rate;
            let mut cells = vec![format!("{:.2}%", dr * 100.0)];
            for col_idx in 0..3 {
                let cell = &report.sensitivity[row_idx * 3 + col_idx];
                let text = if let Some(price) = cell.implied_share_price {
                    format!("${price:.2}")
                } else if let Some(ev) = cell.enterprise_value {
                    fmt_usd_compact(ev)
                } else {
                    "n/a".to_string()
                };
                cells.push(text);
            }
            push_md_row(&mut out, &cells);
        }
    }

    if !report.warnings.is_empty() {
        let _ = writeln!(out, "\nWarnings: {}", report.warnings.join("; "));
    }
    out
}

pub fn render_verify_table(report: &VerifyReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "### Verification — {} (status: {})",
        report.company.as_deref().unwrap_or("Unknown"),
        report.status.to_ascii_uppercase()
    );
    let _ = writeln!(
        out,
        "Verified: {} | Mismatch: {} | Not found: {} | Period: {}",
        report.verified_count,
        report.mismatch_count,
        report.not_found_count,
        report.period_end.as_deref().unwrap_or("-")
    );
    let _ = writeln!(out);
    push_md_row(
        &mut out,
        &[
            "STATUS".to_string(),
            "METRIC".to_string(),
            "CLAIMED".to_string(),
            "SEC OBSERVED".to_string(),
            "DELTA".to_string(),
            "ACCESSION".to_string(),
        ],
    );
    push_md_sep(&mut out, 6);
    for r in &report.results {
        let badge = match r.status.as_str() {
            "verified" => "✓ VERIFIED",
            "mismatch" => "✗ MISMATCH",
            _ => "? NOT FOUND",
        };
        let unit = r.unit.as_deref().unwrap_or("");
        let claimed = format_metric_val(Some(r.claimed_value), unit);
        let observed = r
            .observed_display
            .clone()
            .unwrap_or_else(|| format_metric_val(r.observed_value, unit));
        let delta = r
            .delta
            .map(|d| format!("{d:+.4}"))
            .unwrap_or_else(|| "-".to_string());
        push_md_row(
            &mut out,
            &[
                badge.to_string(),
                r.metric.clone(),
                claimed,
                observed,
                delta,
                r.accession.clone().unwrap_or_else(|| "-".to_string()),
            ],
        );
    }
    if let Some(url) = report.source_urls.first() {
        let _ = writeln!(out, "\nSource: {url}");
    }
    out
}

pub fn render_timeline_table(report: &TimelineReport) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "### Timeline — {} (CIK {}, {} events)",
        report.company.as_deref().unwrap_or("Unknown"),
        report.cik,
        report.event_count
    );
    let _ = writeln!(out);
    push_md_row(
        &mut out,
        &[
            "DATE".to_string(),
            "CATEGORY".to_string(),
            "FORM".to_string(),
            "ACCESSION".to_string(),
            "SUMMARY".to_string(),
        ],
    );
    push_md_sep(&mut out, 5);
    for ev in &report.events {
        push_md_row(
            &mut out,
            &[
                ev.date.clone(),
                ev.category.clone(),
                ev.form.clone(),
                ev.accession.clone(),
                clip_line(&ev.summary, 64),
            ],
        );
    }
    out
}

fn short_metric_label(metric: &str) -> String {
    match metric {
        "revenue_growth" => "REV GRW".to_string(),
        "gross_margin" => "GROSS".to_string(),
        "operating_margin" => "OP MRG".to_string(),
        "net_margin" => "NET MRG".to_string(),
        "free_cash_flow" => "FCF".to_string(),
        "free_cash_flow_margin" => "FCF MRG".to_string(),
        "return_on_equity" => "ROE".to_string(),
        "return_on_assets" => "ROA".to_string(),
        "debt_to_equity" => "D/E".to_string(),
        "current_ratio" => "CURR".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

fn format_metric_val(value: Option<f64>, unit: &str) -> String {
    let Some(v) = value else {
        return "-".to_string();
    };
    match unit {
        "USD" => fmt_usd_compact(v),
        "ratio" | "%" => format!("{:.2}%", v * 100.0),
        "multiple" | "x" => format!("{v:.2}x"),
        _ => {
            if v.abs() >= 1e6 {
                fmt_usd_compact(v)
            } else {
                format!("{v:.4}")
            }
        }
    }
}

fn fmt_usd_compact(val: f64) -> String {
    let sign = if val < 0.0 { "-" } else { "" };
    let abs = val.abs();
    if abs >= 1e12 {
        format!("{sign}${:.2}T", abs / 1e12)
    } else if abs >= 1e9 {
        format!("{sign}${:.2}B", abs / 1e9)
    } else if abs >= 1e6 {
        format!("{sign}${:.2}M", abs / 1e6)
    } else {
        format!("{sign}${abs:.0}")
    }
}

fn clip_line(text: &str, max_chars: usize) -> String {
    let clean = text.replace(['\n', '\r', '|'], " ");
    let compact = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= max_chars {
        compact
    } else {
        let mut s: String = compact.chars().take(max_chars.saturating_sub(3)).collect();
        s.push_str("...");
        s
    }
}

fn push_md_row(out: &mut String, cells: &[String]) {
    out.push('|');
    for cell in cells {
        let _ = write!(out, " {} |", cell.replace('|', " "));
    }
    out.push('\n');
}

fn push_md_sep(out: &mut String, cols: usize) {
    out.push('|');
    for _ in 0..cols {
        out.push_str(" --- |");
    }
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sec::finance::{DcfInputs, compute_dcf, verify_claims_against_records};

    #[test]
    fn renders_dcf_sensitivity_and_verify_tables() {
        let dcf = compute_dcf(DcfInputs {
            cik: Some(1),
            company: Some("TEST".to_string()),
            period_end: Some("2026-01-01".to_string()),
            base_fcf: 100.0,
            cash: Some(20.0),
            total_debt: Some(10.0),
            shares: Some(10.0),
            growth_rate: 0.1,
            terminal_growth: 0.025,
            discount_rate: 0.1,
            years: 5,
            inputs_meta: Vec::new(),
            warnings: Vec::new(),
        })
        .unwrap();
        let md = render_dcf_table(&dcf);
        assert!(md.contains("3x3 Sensitivity"));
        assert!(md.contains("WACC \\ g"));

        let verify = verify_claims_against_records(1, &[], &[], &[], 100.0);
        let vmd = render_verify_table(&verify);
        assert!(vmd.contains("Verification"));
    }
}
