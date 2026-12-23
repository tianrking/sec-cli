use std::collections::BTreeSet;

use anyhow::{Result, bail};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::sec::{
    client::SecClient,
    models::{
        FinancialMetricRecord, HealthScoreQuery, HealthScoreRecord, MetricsQuery, StatementQuery,
    },
};

#[derive(Debug, Clone)]
pub struct DcfQuery {
    pub cik: u64,
    pub form: Option<String>,
    pub fcf: Option<f64>,
    pub cash: Option<f64>,
    pub total_debt: Option<f64>,
    pub shares: Option<f64>,
    pub growth_rate: Option<f64>,
    pub terminal_growth: f64,
    pub discount_rate: f64,
    pub years: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct InputProvenance {
    pub name: String,
    pub value: f64,
    pub unit: String,
    pub provenance: String,
    pub accession: Option<String>,
    pub fact_id: Option<String>,
    pub source_url: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct DcfProjectionYear {
    pub year: usize,
    pub projected_fcf: f64,
    pub discount_factor: f64,
    pub present_value: f64,
}

#[derive(Debug, Serialize, Clone)]
pub struct DcfSensitivityCell {
    pub discount_rate: f64,
    pub terminal_growth: f64,
    pub enterprise_value: Option<f64>,
    pub implied_share_price: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct DcfReport {
    pub cik: Option<u64>,
    pub company: Option<String>,
    pub period_end: Option<String>,
    pub inputs: Vec<InputProvenance>,
    pub projections: Vec<DcfProjectionYear>,
    pub pv_explicit_fcf: f64,
    pub terminal_value: f64,
    pub pv_terminal_value: f64,
    pub enterprise_value: f64,
    pub equity_value: Option<f64>,
    pub implied_share_price: Option<f64>,
    pub sensitivity: Vec<DcfSensitivityCell>,
    pub warnings: Vec<String>,
    pub source_urls: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DcfInputs {
    pub cik: Option<u64>,
    pub company: Option<String>,
    pub period_end: Option<String>,
    pub base_fcf: f64,
    pub cash: Option<f64>,
    pub total_debt: Option<f64>,
    pub shares: Option<f64>,
    pub growth_rate: f64,
    pub terminal_growth: f64,
    pub discount_rate: f64,
    pub years: usize,
    pub inputs_meta: Vec<InputProvenance>,
    pub warnings: Vec<String>,
}

pub fn compute_dcf(params: DcfInputs) -> Result<DcfReport> {
    if params.years == 0 || params.years > 30 {
        bail!("DCF projection years must be between 1 and 30");
    }
    if params.discount_rate <= params.terminal_growth {
        bail!(
            "discount_rate ({:.4}) must be greater than terminal_growth ({:.4})",
            params.discount_rate,
            params.terminal_growth
        );
    }

    let (pv_explicit_fcf, terminal_value, pv_terminal_value, enterprise_value, projections) =
        run_dcf_math(
            params.base_fcf,
            params.growth_rate,
            params.terminal_growth,
            params.discount_rate,
            params.years,
        );

    let equity_value = match (params.cash, params.total_debt) {
        (Some(cash), Some(debt)) => Some(enterprise_value - debt + cash),
        (Some(cash), None) => Some(enterprise_value + cash),
        (None, Some(debt)) => Some(enterprise_value - debt),
        (None, None) => None,
    };
    let implied_share_price = match (equity_value, params.shares) {
        (Some(eq), Some(shares)) if shares > 0.0 => Some(eq / shares),
        _ => None,
    };

    let mut sensitivity = Vec::new();
    for dr_delta in [-0.01_f64, 0.0, 0.01] {
        for tg_delta in [-0.005_f64, 0.0, 0.005] {
            let dr = (params.discount_rate + dr_delta).max(0.01);
            let tg = (params.terminal_growth + tg_delta).max(0.0);
            if dr <= tg {
                sensitivity.push(DcfSensitivityCell {
                    discount_rate: round4(dr),
                    terminal_growth: round4(tg),
                    enterprise_value: None,
                    implied_share_price: None,
                });
                continue;
            }
            let (_, _, _, ev, _) =
                run_dcf_math(params.base_fcf, params.growth_rate, tg, dr, params.years);
            let eq = ev - params.total_debt.unwrap_or(0.0) + params.cash.unwrap_or(0.0);
            let price = params.shares.filter(|&s| s > 0.0).map(|s| round2(eq / s));
            sensitivity.push(DcfSensitivityCell {
                discount_rate: round4(dr),
                terminal_growth: round4(tg),
                enterprise_value: Some(round2(ev)),
                implied_share_price: price,
            });
        }
    }

    let mut urls = BTreeSet::new();
    for meta in &params.inputs_meta {
        if let Some(url) = &meta.source_url {
            urls.insert(url.clone());
        }
    }

    Ok(DcfReport {
        cik: params.cik,
        company: params.company,
        period_end: params.period_end,
        inputs: params.inputs_meta,
        projections,
        pv_explicit_fcf: round2(pv_explicit_fcf),
        terminal_value: round2(terminal_value),
        pv_terminal_value: round2(pv_terminal_value),
        enterprise_value: round2(enterprise_value),
        equity_value: equity_value.map(round2),
        implied_share_price: implied_share_price.map(round2),
        sensitivity,
        warnings: params.warnings,
        source_urls: urls.into_iter().collect(),
    })
}

fn run_dcf_math(
    base_fcf: f64,
    growth_rate: f64,
    terminal_growth: f64,
    discount_rate: f64,
    years: usize,
) -> (f64, f64, f64, f64, Vec<DcfProjectionYear>) {
    let mut projections = Vec::with_capacity(years);
    let mut pv_explicit = 0.0;
    let mut last_fcf = base_fcf;

    for year in 1..=years {
        let projected_fcf = base_fcf * (1.0 + growth_rate).powi(year as i32);
        let discount_factor = 1.0 / (1.0 + discount_rate).powi(year as i32);
        let present_value = projected_fcf * discount_factor;
        pv_explicit += present_value;
        last_fcf = projected_fcf;
        projections.push(DcfProjectionYear {
            year,
            projected_fcf: round2(projected_fcf),
            discount_factor: round4(discount_factor),
            present_value: round2(present_value),
        });
    }

    let terminal_value = last_fcf * (1.0 + terminal_growth) / (discount_rate - terminal_growth);
    let terminal_discount = 1.0 / (1.0 + discount_rate).powi(years as i32);
    let pv_terminal_value = terminal_value * terminal_discount;
    let enterprise_value = pv_explicit + pv_terminal_value;
    (
        pv_explicit,
        terminal_value,
        pv_terminal_value,
        enterprise_value,
        projections,
    )
}

#[derive(Debug, Clone, Deserialize)]
pub struct NumericClaim {
    pub metric: String,
    pub value: f64,
    pub unit: Option<String>,
    pub raw_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VerifyQuery {
    pub cik: u64,
    pub form: Option<String>,
    pub text: Option<String>,
    pub claims: Vec<NumericClaim>,
    pub tolerance_bps: f64,
}

#[derive(Debug, Serialize)]
pub struct VerifyClaimResult {
    pub metric: String,
    pub claimed_value: f64,
    pub raw_text: Option<String>,
    pub observed_value: Option<f64>,
    pub observed_display: Option<String>,
    pub unit: Option<String>,
    pub delta: Option<f64>,
    pub tolerance_used: f64,
    pub status: String,
    pub period_end: Option<String>,
    pub accession: Option<String>,
    pub fact_id: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct VerifyReport {
    pub cik: u64,
    pub company: Option<String>,
    pub period_end: Option<String>,
    pub status: String,
    pub verified_count: usize,
    pub mismatch_count: usize,
    pub not_found_count: usize,
    pub results: Vec<VerifyClaimResult>,
    pub source_urls: Vec<String>,
}

impl SecClient {
    pub async fn dcf_valuation(&self, query: DcfQuery) -> Result<DcfReport> {
        let form = query.form.clone().or_else(|| Some("10-K".to_string()));
        let (metrics, balance_rows, income_rows) = tokio::join!(
            self.financial_metrics(MetricsQuery {
                cik: query.cik,
                form: form.clone(),
                unit: None,
                latest: 2,
            }),
            self.financial_statements(StatementQuery {
                cik: query.cik,
                statement: "balance".to_string(),
                form: form.clone(),
                unit: None,
                latest: 1,
            }),
            self.financial_statements(StatementQuery {
                cik: query.cik,
                statement: "income".to_string(),
                form,
                unit: None,
                latest: 1,
            })
        );

        let metrics = metrics.unwrap_or_default();
        let statements = balance_rows.unwrap_or_default();
        let income_rows = income_rows.unwrap_or_default();
        let mut warnings = Vec::new();
        let mut inputs_meta = Vec::new();

        let company = metrics
            .first()
            .and_then(|m| m.company.clone())
            .or_else(|| statements.first().and_then(|s| s.company.clone()));
        let period_end = metrics.first().and_then(|m| m.period_end.clone());

        let base_fcf = if let Some(val) = query.fcf {
            inputs_meta.push(assumed("base_fcf", val, "USD", Some("user override")));
            val
        } else if let Some(rec) = latest_metric(&metrics, "free_cash_flow")
            && let Some(val) = rec.value
        {
            inputs_meta.push(observed_from_metric("base_fcf", rec, val));
            val
        } else {
            bail!(
                "no observed free_cash_flow found for CIK {}; pass --fcf explicitly",
                query.cik
            );
        };

        let cash = if let Some(val) = query.cash {
            inputs_meta.push(assumed(
                "cash_and_equivalents",
                val,
                "USD",
                Some("user override"),
            ));
            Some(val)
        } else if let Some(row) = statements
            .iter()
            .find(|r| r.line_item == "cash_and_equivalents" && r.numeric_value.is_some())
        {
            let val = row.numeric_value.unwrap_or(0.0);
            inputs_meta.push(InputProvenance {
                name: "cash_and_equivalents".to_string(),
                value: val,
                unit: row.unit.clone(),
                provenance: "observed".to_string(),
                accession: row.accession.clone(),
                fact_id: row.fact_id.clone(),
                source_url: row.source_url.clone(),
                note: None,
            });
            Some(val)
        } else {
            warnings.push("cash_and_equivalents not found; equity bridge omits cash".to_string());
            None
        };

        let total_debt = if let Some(val) = query.total_debt {
            inputs_meta.push(assumed("total_debt", val, "USD", Some("user override")));
            Some(val)
        } else if let Some(rec) = latest_metric(&metrics, "total_debt")
            && let Some(val) = rec.value
        {
            inputs_meta.push(observed_from_metric("total_debt", rec, val));
            Some(val)
        } else {
            warnings.push("total_debt not found; equity bridge omits debt".to_string());
            None
        };

        let shares = if let Some(val) = query.shares {
            inputs_meta.push(assumed(
                "shares_outstanding",
                val,
                "shares",
                Some("user override"),
            ));
            Some(val)
        } else if let Some(row) = income_rows
            .iter()
            .find(|r| r.line_item == "shares_diluted" && r.numeric_value.is_some_and(|v| v > 0.0))
        {
            let val = row.numeric_value.unwrap_or(0.0);
            inputs_meta.push(InputProvenance {
                name: "shares_diluted".to_string(),
                value: val,
                unit: row.unit.clone(),
                provenance: "observed".to_string(),
                accession: row.accession.clone(),
                fact_id: row.fact_id.clone(),
                source_url: row.source_url.clone(),
                note: row.end.as_ref().map(|p| format!("period_end={p}")),
            });
            Some(val)
        } else {
            warnings.push("pass --shares to compute implied per-share value".to_string());
            None
        };

        let growth_rate = if let Some(g) = query.growth_rate {
            inputs_meta.push(assumed("growth_rate", g, "ratio", Some("user override")));
            g
        } else if let Some(rec) = latest_metric(&metrics, "revenue_growth")
            && let Some(val) = rec.value
        {
            let capped = val.clamp(-0.10, 0.25);
            inputs_meta.push(InputProvenance {
                name: "growth_rate".to_string(),
                value: capped,
                unit: "ratio".to_string(),
                provenance: "assumed".to_string(),
                accession: rec.components.first().and_then(|c| c.accession.clone()),
                fact_id: rec.components.first().and_then(|c| c.fact_id.clone()),
                source_url: rec.source_urls.first().cloned(),
                note: Some(format!(
                    "seeded from observed revenue_growth ({:.4}), clamped to [-10%, 25%]",
                    val
                )),
            });
            capped
        } else {
            inputs_meta.push(assumed(
                "growth_rate",
                0.08,
                "ratio",
                Some("default assumption"),
            ));
            0.08
        };

        inputs_meta.push(assumed(
            "terminal_growth",
            query.terminal_growth,
            "ratio",
            Some("model assumption"),
        ));
        inputs_meta.push(assumed(
            "discount_rate",
            query.discount_rate,
            "ratio",
            Some("model assumption (WACC)"),
        ));

        compute_dcf(DcfInputs {
            cik: Some(query.cik),
            company,
            period_end,
            base_fcf,
            cash,
            total_debt,
            shares,
            growth_rate,
            terminal_growth: query.terminal_growth,
            discount_rate: query.discount_rate,
            years: query.years,
            inputs_meta,
            warnings,
        })
    }

    pub async fn verify_claims(&self, query: VerifyQuery) -> Result<VerifyReport> {
        let mut claims = query.claims;
        if let Some(text) = &query.text {
            claims.extend(extract_claims_from_text(text));
        }
        if claims.is_empty() {
            bail!(
                "no numeric claims found to verify; pass --text with labeled metrics or structured claims JSON"
            );
        }

        let (metrics_res, scores_res) = tokio::join!(
            self.financial_metrics(MetricsQuery {
                cik: query.cik,
                form: query.form.clone(),
                unit: None,
                latest: 2,
            }),
            self.health_scores(HealthScoreQuery {
                cik: query.cik,
                form: query.form,
                unit: None,
                latest: 1,
            })
        );
        let metrics = metrics_res?;
        let scores = scores_res.unwrap_or_default();

        Ok(verify_claims_against_records(
            query.cik,
            &claims,
            &metrics,
            &scores,
            query.tolerance_bps,
        ))
    }
}

pub fn verify_claims_against_records(
    cik: u64,
    claims: &[NumericClaim],
    metrics: &[FinancialMetricRecord],
    scores: &[HealthScoreRecord],
    tolerance_bps: f64,
) -> VerifyReport {
    let mut urls = BTreeSet::new();
    let mut verified_count = 0usize;
    let mut mismatch_count = 0usize;
    let mut not_found_count = 0usize;
    let mut results = Vec::new();
    let company = metrics
        .first()
        .and_then(|m| m.company.clone())
        .or_else(|| scores.first().and_then(|s| s.company.clone()));
    let period_end = metrics.first().and_then(|m| m.period_end.clone());

    for claim in claims {
        let canonical = canonical_metric_name(&claim.metric);
        if let Some(rec) = latest_metric(metrics, &canonical)
            && let Some(observed) = rec.value
        {
            let tol = if rec.unit == "ratio" {
                tolerance_bps / 10_000.0
            } else {
                observed.abs() * (tolerance_bps / 10_000.0)
            }
            .max(1e-6);
            let delta = claim.value - observed;
            let matched = delta.abs() <= tol;
            if matched {
                verified_count += 1;
            } else {
                mismatch_count += 1;
            }
            urls.extend(rec.source_urls.iter().cloned());
            let primary_comp = rec
                .components
                .iter()
                .find(|c| c.fact_id.is_some() || c.source_url.is_some());
            results.push(VerifyClaimResult {
                metric: canonical,
                claimed_value: claim.value,
                raw_text: claim.raw_text.clone(),
                observed_value: Some(observed),
                observed_display: rec.display_value.clone(),
                unit: Some(rec.unit.clone()),
                delta: Some(round4(delta)),
                tolerance_used: round4(tol),
                status: if matched { "verified" } else { "mismatch" }.to_string(),
                period_end: rec.period_end.clone(),
                accession: primary_comp.and_then(|c| c.accession.clone()),
                fact_id: primary_comp.and_then(|c| c.fact_id.clone()),
                source_url: primary_comp
                    .and_then(|c| c.source_url.clone())
                    .or_else(|| rec.source_urls.first().cloned()),
            });
            continue;
        }

        if let Some(score) = scores.iter().find(|s| {
            s.score_name
                .to_ascii_lowercase()
                .contains(&canonical.to_ascii_lowercase())
        }) && let Some(observed) = score.score
        {
            let tol = (tolerance_bps / 10_000.0).max(0.05);
            let delta = claim.value - observed;
            let matched = delta.abs() <= tol;
            if matched {
                verified_count += 1;
            } else {
                mismatch_count += 1;
            }
            urls.extend(score.source_urls.iter().cloned());
            results.push(VerifyClaimResult {
                metric: score.score_name.clone(),
                claimed_value: claim.value,
                raw_text: claim.raw_text.clone(),
                observed_value: Some(observed),
                observed_display: Some(format!("{observed:.2}")),
                unit: Some("score".to_string()),
                delta: Some(round4(delta)),
                tolerance_used: round4(tol),
                status: if matched { "verified" } else { "mismatch" }.to_string(),
                period_end: score.period_end.clone(),
                accession: None,
                fact_id: None,
                source_url: score.source_urls.first().cloned(),
            });
            continue;
        }

        not_found_count += 1;
        results.push(VerifyClaimResult {
            metric: canonical,
            claimed_value: claim.value,
            raw_text: claim.raw_text.clone(),
            observed_value: None,
            observed_display: None,
            unit: claim.unit.clone(),
            delta: None,
            tolerance_used: tolerance_bps / 10_000.0,
            status: "not_found".to_string(),
            period_end: None,
            accession: None,
            fact_id: None,
            source_url: None,
        });
    }

    let status = if mismatch_count > 0 {
        "mismatch"
    } else if verified_count > 0 && not_found_count == 0 {
        "verified"
    } else {
        "partial"
    }
    .to_string();

    VerifyReport {
        cik,
        company,
        period_end,
        status,
        verified_count,
        mismatch_count,
        not_found_count,
        results,
        source_urls: urls.into_iter().collect(),
    }
}

pub fn extract_claims_from_text(text: &str) -> Vec<NumericClaim> {
    let patterns: &[(&str, &str)] = &[
        (
            "gross_margin",
            r"(?i)(?:gross[\s_]+margin|毛利率)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "operating_margin",
            r"(?i)(?:operating[\s_]+margin|营业利润率)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "net_margin",
            r"(?i)(?:net[\s_]+margin|净利率)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "revenue_growth",
            r"(?i)(?:revenue[\s_]+growth|营收增速|收入增速)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "return_on_equity",
            r"(?i)(?:return[\s_]+on[\s_]+equity|\broe\b)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "return_on_assets",
            r"(?i)(?:return[\s_]+on[\s_]+assets|\broa\b)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "roic",
            r"(?i)(?:\broic\b)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|bps)?",
        ),
        (
            "free_cash_flow",
            r"(?i)(?:free[\s_]+cash[\s_]+flow|\bfcf\b|自由现金流)\s*[:=is为约]?\s*\$?\s*([-+]?\d+(?:\.\d+)?)\s*(t|trillion|b|bn|billion|m|mn|million|k|thousand)?",
        ),
        (
            "total_debt",
            r"(?i)(?:total[\s_]+debt|总债务|总负债)\s*[:=is为约]?\s*\$?\s*([-+]?\d+(?:\.\d+)?)\s*(t|trillion|b|bn|billion|m|mn|million|k|thousand)?",
        ),
        (
            "current_ratio",
            r"(?i)(?:current[\s_]+ratio|流动比率)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*x?",
        ),
        (
            "debt_to_equity",
            r"(?i)(?:debt[\s_]+to[\s_]+equity|负债权益比)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)\s*(%|x)?",
        ),
        (
            "piotroski",
            r"(?i)(?:piotroski(?:\s+f-?score)?)\s*[:=is为约]?\s*([-+]?\d+(?:\.\d+)?)",
        ),
    ];

    let mut claims = Vec::new();
    for &(metric, pattern) in patterns {
        let Ok(re) = Regex::new(pattern) else {
            continue;
        };
        for caps in re.captures_iter(text) {
            let Some(num_str) = caps.get(1).map(|m| m.as_str()) else {
                continue;
            };
            let Ok(raw_num) = num_str.parse::<f64>() else {
                continue;
            };
            let unit_str = caps
                .get(2)
                .map(|m| m.as_str().to_ascii_lowercase())
                .unwrap_or_default();
            let value = match unit_str.as_str() {
                "%" => raw_num / 100.0,
                "bps" => raw_num / 10_000.0,
                "t" | "trillion" => raw_num * 1e12,
                "b" | "bn" | "billion" => raw_num * 1e9,
                "m" | "mn" | "million" => raw_num * 1e6,
                "k" | "thousand" => raw_num * 1e3,
                _ => raw_num,
            };
            claims.push(NumericClaim {
                metric: metric.to_string(),
                value,
                unit: (!unit_str.is_empty()).then_some(unit_str),
                raw_text: caps.get(0).map(|m| m.as_str().to_string()),
            });
        }
    }
    claims
}

fn canonical_metric_name(name: &str) -> String {
    match name
        .trim()
        .to_ascii_lowercase()
        .replace(['-', ' '], "_")
        .as_str()
    {
        "roe" => "return_on_equity".to_string(),
        "roa" => "return_on_assets".to_string(),
        "fcf" => "free_cash_flow".to_string(),
        "f_score" | "piotroski_f_score" => "piotroski".to_string(),
        other => other.to_string(),
    }
}

fn latest_metric<'a>(
    records: &'a [FinancialMetricRecord],
    metric: &str,
) -> Option<&'a FinancialMetricRecord> {
    records
        .iter()
        .filter(|r| r.metric.eq_ignore_ascii_case(metric))
        .max_by(|a, b| a.period_end.cmp(&b.period_end))
}

fn observed_from_metric(name: &str, rec: &FinancialMetricRecord, value: f64) -> InputProvenance {
    let comp = rec
        .components
        .iter()
        .find(|c| c.fact_id.is_some() || c.source_url.is_some());
    InputProvenance {
        name: name.to_string(),
        value,
        unit: rec.unit.clone(),
        provenance: "observed".to_string(),
        accession: comp.and_then(|c| c.accession.clone()),
        fact_id: comp.and_then(|c| c.fact_id.clone()),
        source_url: comp
            .and_then(|c| c.source_url.clone())
            .or_else(|| rec.source_urls.first().cloned()),
        note: rec.period_end.as_ref().map(|p| format!("period_end={p}")),
    }
}

fn assumed(name: &str, value: f64, unit: &str, note: Option<&str>) -> InputProvenance {
    InputProvenance {
        name: name.to_string(),
        value,
        unit: unit.to_string(),
        provenance: "assumed".to_string(),
        accession: None,
        fact_id: None,
        source_url: None,
        note: note.map(str::to_string),
    }
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn round4(val: f64) -> f64 {
    (val * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_exact_dcf_and_sensitivity_grid() {
        let report = compute_dcf(DcfInputs {
            cik: Some(1045810),
            company: Some("NVIDIA".to_string()),
            period_end: Some("2026-01-25".to_string()),
            base_fcf: 100.0,
            cash: Some(40.0),
            total_debt: Some(10.0),
            shares: Some(10.0),
            growth_rate: 0.10,
            terminal_growth: 0.02,
            discount_rate: 0.10,
            years: 5,
            inputs_meta: vec![assumed("base_fcf", 100.0, "USD", None)],
            warnings: Vec::new(),
        })
        .unwrap();

        // With g = WACC = 10%, each year's PV equals base_fcf = 100.0!
        assert!((report.pv_explicit_fcf - 500.0).abs() < 0.01);
        assert_eq!(report.projections.len(), 5);
        assert_eq!(report.sensitivity.len(), 9);
        assert!(report.equity_value.unwrap() > report.enterprise_value);
        assert!(report.implied_share_price.unwrap() > 0.0);
    }

    #[test]
    fn rejects_invalid_wacc_less_than_terminal_growth() {
        let res = compute_dcf(DcfInputs {
            cik: None,
            company: None,
            period_end: None,
            base_fcf: 100.0,
            cash: None,
            total_debt: None,
            shares: None,
            growth_rate: 0.10,
            terminal_growth: 0.05,
            discount_rate: 0.04,
            years: 5,
            inputs_meta: Vec::new(),
            warnings: Vec::new(),
        });
        assert!(res.is_err());
    }

    #[test]
    fn extracts_and_verifies_english_and_chinese_claims() {
        let claims = extract_claims_from_text(
            "Gross margin is 75.0%, FCF: $60.9B, 毛利率 75.0%, current ratio 2.5x",
        );
        assert!(
            claims
                .iter()
                .any(|c| c.metric == "gross_margin" && (c.value - 0.75).abs() < 1e-6)
        );
        assert!(
            claims
                .iter()
                .any(|c| c.metric == "free_cash_flow" && (c.value - 60.9e9).abs() < 1.0)
        );
        assert!(
            claims
                .iter()
                .any(|c| c.metric == "current_ratio" && (c.value - 2.5).abs() < 1e-6)
        );

        let metrics = vec![FinancialMetricRecord {
            cik: 1,
            company: Some("TEST".to_string()),
            metric: "gross_margin".to_string(),
            category: "profitability".to_string(),
            value: Some(0.7498),
            display_value: Some("74.98%".to_string()),
            unit: "ratio".to_string(),
            fiscal_year: Some(2026),
            fiscal_period: Some("FY".to_string()),
            form: Some("10-K".to_string()),
            period_end: Some("2026-01-25".to_string()),
            calculation: "gross_profit / revenue".to_string(),
            components: Vec::new(),
            source_urls: vec!["https://sec.gov/test".to_string()],
        }];

        let report = verify_claims_against_records(
            1,
            &[
                NumericClaim {
                    metric: "gross_margin".to_string(),
                    value: 0.75,
                    unit: Some("%".to_string()),
                    raw_text: None,
                },
                NumericClaim {
                    metric: "operating_margin".to_string(),
                    value: 0.50,
                    unit: Some("%".to_string()),
                    raw_text: None,
                },
            ],
            &metrics,
            &[],
            100.0,
        );
        assert_eq!(report.verified_count, 1);
        assert_eq!(report.not_found_count, 1);
        assert_eq!(report.mismatch_count, 0);
    }
}
