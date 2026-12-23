use axum::{
    Json,
    extract::{Query, State},
};
use serde_json::json;

use super::{
    AppState,
    errors::ApiResult,
    helpers::resolve_cik,
    params::{
        AgentPackParams, CompareParams, DcfParams, DiffParams, TimelineParams, VerifyBody,
        sections_list,
    },
};
use crate::sec::{
    AgentPackQuery, CompareQuery, DcfQuery, FilingDiffQuery, TimelineQuery, VerifyQuery,
};

pub(super) async fn agent_pack(
    State(state): State<AppState>,
    Query(params): Query<AgentPackParams>,
) -> ApiResult<Json<serde_json::Value>> {
    let cik = resolve_cik(&state.client, params.ticker.as_deref(), params.cik).await?;
    let record = state
        .client
        .agent_pack(AgentPackQuery {
            cik,
            form: params.form.unwrap_or_else(|| "10-K".to_string()),
            latest: params.latest.unwrap_or(1),
            sections: sections_list(params.sections),
            section_limit_bytes: params.section_limit_bytes.or(Some(20_000)),
            metrics_latest: params.metrics_latest.unwrap_or(4),
        })
        .await?;
    Ok(Json(json!(record)))
}

pub(super) async fn diff_filings(
    State(state): State<AppState>,
    Query(params): Query<DiffParams>,
) -> ApiResult<Json<serde_json::Value>> {
    let cik = resolve_cik(&state.client, params.ticker.as_deref(), params.cik).await?;
    let record = state
        .client
        .diff_filings(FilingDiffQuery {
            cik,
            form: params.form.unwrap_or_else(|| "10-K".to_string()),
            current_accession: params.current,
            previous_accession: params.previous,
            sections: sections_list(params.sections),
            section_limit_bytes: params.section_limit_bytes.unwrap_or(40_000),
            max_changes_per_section: params.max_changes.unwrap_or(25),
            include_amends: params.include_amends.unwrap_or(false),
            sort_by_impact: params.sort_by_impact.unwrap_or(false),
            min_pct_change: params.min_pct_change,
        })
        .await?;
    Ok(Json(json!(record)))
}

pub(super) async fn compare_companies(
    State(state): State<AppState>,
    Query(params): Query<CompareParams>,
) -> ApiResult<Json<serde_json::Value>> {
    let tickers = params
        .tickers
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    let metrics = params
        .metrics
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let form = match params
        .form
        .as_deref()
        .unwrap_or("10-K")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "all" => None,
        "annual" => Some("10-K".to_string()),
        "quarterly" => Some("10-Q".to_string()),
        _ => Some(params.form.unwrap_or_else(|| "10-K".to_string())),
    };
    let report = state
        .client
        .compare_companies(CompareQuery {
            tickers,
            form,
            unit: params.unit,
            metrics,
        })
        .await?;
    Ok(Json(json!(report)))
}

pub(super) async fn dcf_valuation(
    State(state): State<AppState>,
    Query(params): Query<DcfParams>,
) -> ApiResult<Json<serde_json::Value>> {
    let cik = resolve_cik(&state.client, params.ticker.as_deref(), params.cik).await?;
    let report = state
        .client
        .dcf_valuation(DcfQuery {
            cik,
            form: Some(params.form.unwrap_or_else(|| "10-K".to_string())),
            fcf: params.fcf,
            cash: params.cash,
            total_debt: params.total_debt,
            shares: params.shares,
            growth_rate: params.growth_rate,
            terminal_growth: params.terminal_growth.unwrap_or(0.025),
            discount_rate: params.discount_rate.unwrap_or(0.10),
            years: params.years.unwrap_or(5),
        })
        .await?;
    Ok(Json(json!(report)))
}

pub(super) async fn verify_claims(
    State(state): State<AppState>,
    Json(body): Json<VerifyBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let cik = resolve_cik(&state.client, body.ticker.as_deref(), body.cik).await?;
    let report = state
        .client
        .verify_claims(VerifyQuery {
            cik,
            form: Some(body.form.unwrap_or_else(|| "10-K".to_string())),
            text: body.text,
            claims: body.claims.unwrap_or_default(),
            tolerance_bps: body.tolerance_bps.unwrap_or(100.0),
        })
        .await?;
    Ok(Json(json!(report)))
}

pub(super) async fn timeline(
    State(state): State<AppState>,
    Query(params): Query<TimelineParams>,
) -> ApiResult<Json<serde_json::Value>> {
    let cik = resolve_cik(&state.client, params.ticker.as_deref(), params.cik).await?;
    let forms = params
        .forms
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let report = state
        .client
        .company_timeline(TimelineQuery {
            cik,
            forms,
            since: params.since,
            limit: params.limit.unwrap_or(30),
            include_amends: params.include_amends.unwrap_or(false),
        })
        .await?;
    Ok(Json(json!(report)))
}
