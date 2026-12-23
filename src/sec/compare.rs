use std::collections::BTreeSet;

use anyhow::{Result, bail};
use serde::Serialize;
use tokio::task::JoinSet;

use crate::sec::{
    client::SecClient,
    models::{FinancialMetricRecord, HealthScoreQuery, HealthScoreRecord, MetricsQuery},
};

pub const DEFAULT_COMPARE_METRICS: &[&str] = &[
    "revenue_growth",
    "gross_margin",
    "operating_margin",
    "net_margin",
    "free_cash_flow",
    "free_cash_flow_margin",
    "return_on_equity",
    "return_on_assets",
    "roic",
    "debt_to_equity",
    "current_ratio",
];

#[derive(Debug, Clone)]
pub struct CompareQuery {
    pub tickers: Vec<String>,
    pub form: Option<String>,
    pub unit: Option<String>,
    pub metrics: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CompareReport {
    pub status: String,
    pub period_form: Option<String>,
    pub metrics_requested: Vec<String>,
    pub company_count: usize,
    pub companies: Vec<CompareCompanyRecord>,
}

#[derive(Debug, Serialize)]
pub struct CompareCompanyRecord {
    pub ticker: String,
    pub cik: Option<u64>,
    pub company: Option<String>,
    pub status: String,
    pub error: Option<String>,
    pub period_end: Option<String>,
    pub metrics: Vec<CompareMetricValue>,
    pub scores: Vec<CompareScoreValue>,
    pub source_urls: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CompareMetricValue {
    pub metric: String,
    pub value: Option<f64>,
    pub display_value: Option<String>,
    pub unit: String,
    pub period_end: Option<String>,
    pub fact_id: Option<String>,
    pub accession: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CompareScoreValue {
    pub score_name: String,
    pub score: Option<f64>,
    pub max_score: Option<f64>,
    pub rating: String,
    pub period_end: Option<String>,
    pub source_urls: Vec<String>,
}

impl SecClient {
    pub async fn compare_companies(&self, query: CompareQuery) -> Result<CompareReport> {
        if query.tickers.is_empty() {
            bail!("provide at least one ticker to compare");
        }
        let metrics_requested = if query.metrics.is_empty() {
            DEFAULT_COMPARE_METRICS
                .iter()
                .map(|m| (*m).to_string())
                .collect()
        } else {
            query.metrics.clone()
        };

        let mut tasks = JoinSet::new();
        for (idx, raw_ticker) in query.tickers.iter().cloned().enumerate() {
            let client = self.clone();
            let form = query.form.clone();
            let unit = query.unit.clone();
            let metrics_filter = metrics_requested.clone();
            tasks.spawn(async move {
                let ticker = raw_ticker.trim().to_ascii_uppercase();
                let record =
                    fetch_company_compare(&client, ticker, form, unit, &metrics_filter).await;
                (idx, record)
            });
        }

        let mut indexed = Vec::new();
        while let Some(joined) = tasks.join_next().await {
            if let Ok(item) = joined {
                indexed.push(item);
            }
        }
        indexed.sort_by_key(|(idx, _)| *idx);
        let companies: Vec<CompareCompanyRecord> = indexed.into_iter().map(|(_, r)| r).collect();
        let status = if companies.iter().all(|c| c.status == "complete") {
            "complete"
        } else {
            "partial"
        }
        .to_string();

        Ok(CompareReport {
            status,
            period_form: query.form,
            metrics_requested,
            company_count: companies.len(),
            companies,
        })
    }
}

async fn fetch_company_compare(
    client: &SecClient,
    ticker: String,
    form: Option<String>,
    unit: Option<String>,
    metrics_filter: &[String],
) -> CompareCompanyRecord {
    let cik = match client.cik_for_ticker(&ticker).await {
        Ok(cik) => cik,
        Err(error) => {
            return CompareCompanyRecord {
                ticker,
                cik: None,
                company: None,
                status: "error".to_string(),
                error: Some(error.to_string()),
                period_end: None,
                metrics: Vec::new(),
                scores: Vec::new(),
                source_urls: Vec::new(),
            };
        }
    };

    let (metrics_res, scores_res) = tokio::join!(
        client.financial_metrics(MetricsQuery {
            cik,
            form: form.clone(),
            unit: unit.clone(),
            latest: 1,
        }),
        client.health_scores(HealthScoreQuery {
            cik,
            form,
            unit,
            latest: 1,
        })
    );

    let mut urls = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut company_name = None;
    let mut period_end = None;

    let metrics = match metrics_res {
        Ok(records) => select_compare_metrics(
            &records,
            metrics_filter,
            &mut urls,
            &mut company_name,
            &mut period_end,
        ),
        Err(error) => {
            warnings.push(format!("metrics failed: {error}"));
            Vec::new()
        }
    };
    let scores = match scores_res {
        Ok(records) => {
            select_compare_scores(&records, &mut urls, &mut company_name, &mut period_end)
        }
        Err(error) => {
            warnings.push(format!("scores failed: {error}"));
            Vec::new()
        }
    };

    let status = if warnings.is_empty() && !metrics.is_empty() {
        "complete"
    } else {
        "partial"
    }
    .to_string();

    CompareCompanyRecord {
        ticker,
        cik: Some(cik),
        company: company_name,
        status,
        error: (!warnings.is_empty()).then(|| warnings.join("; ")),
        period_end,
        metrics,
        scores,
        source_urls: urls.into_iter().collect(),
    }
}

fn select_compare_metrics(
    records: &[FinancialMetricRecord],
    requested: &[String],
    urls: &mut BTreeSet<String>,
    company_name: &mut Option<String>,
    period_end: &mut Option<String>,
) -> Vec<CompareMetricValue> {
    let mut out = Vec::new();
    for name in requested {
        let matched = records
            .iter()
            .filter(|r| r.metric.eq_ignore_ascii_case(name))
            .max_by(|a, b| a.period_end.cmp(&b.period_end));
        if let Some(record) = matched {
            if company_name.is_none() {
                *company_name = record.company.clone();
            }
            if period_end.is_none() {
                *period_end = record.period_end.clone();
            }
            urls.extend(record.source_urls.iter().cloned());
            let primary_comp = record
                .components
                .iter()
                .find(|c| c.fact_id.is_some() || c.source_url.is_some());
            out.push(CompareMetricValue {
                metric: record.metric.clone(),
                value: record.value,
                display_value: record.display_value.clone(),
                unit: record.unit.clone(),
                period_end: record.period_end.clone(),
                fact_id: primary_comp.and_then(|c| c.fact_id.clone()),
                accession: primary_comp.and_then(|c| c.accession.clone()),
                source_url: primary_comp
                    .and_then(|c| c.source_url.clone())
                    .or_else(|| record.source_urls.first().cloned()),
            });
        }
    }
    out
}

fn select_compare_scores(
    records: &[HealthScoreRecord],
    urls: &mut BTreeSet<String>,
    company_name: &mut Option<String>,
    period_end: &mut Option<String>,
) -> Vec<CompareScoreValue> {
    let mut out = Vec::new();
    for record in records {
        if company_name.is_none() {
            *company_name = record.company.clone();
        }
        if period_end.is_none() {
            *period_end = record.period_end.clone();
        }
        urls.extend(record.source_urls.iter().cloned());
        out.push(CompareScoreValue {
            score_name: record.score_name.clone(),
            score: record.score,
            max_score: record.max_score,
            rating: record.rating.clone(),
            period_end: record.period_end.clone(),
            source_urls: record.source_urls.clone(),
        });
    }
    out
}
