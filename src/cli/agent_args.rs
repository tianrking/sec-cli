use clap::Args;

#[derive(Args, Debug)]
pub(crate) struct AgentPackArgs {
    #[arg(long, conflicts_with = "cik")]
    pub(crate) ticker: Option<String>,
    #[arg(long)]
    pub(crate) cik: Option<u64>,
    #[arg(long, default_value = "10-K")]
    pub(crate) form: String,
    #[arg(long, default_value_t = 1)]
    pub(crate) latest: usize,
    #[arg(long, value_delimiter = ',')]
    pub(crate) sections: Vec<String>,
    #[arg(long, default_value_t = 20000)]
    pub(crate) section_limit_bytes: usize,
    #[arg(long, default_value_t = 4)]
    pub(crate) metrics_latest: usize,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Args, Debug)]
pub(crate) struct DiffArgs {
    #[arg(long, conflicts_with = "cik")]
    pub(crate) ticker: Option<String>,
    #[arg(long)]
    pub(crate) cik: Option<u64>,
    #[arg(long, default_value = "10-K")]
    pub(crate) form: String,
    /// Optional explicit current accession number.
    #[arg(long)]
    pub(crate) current: Option<String>,
    /// Optional explicit previous accession number.
    #[arg(long)]
    pub(crate) previous: Option<String>,
    /// Comma-separated sections to diff (defaults to risk-factors,mda).
    #[arg(long, value_delimiter = ',')]
    pub(crate) sections: Vec<String>,
    #[arg(long, default_value_t = 40000)]
    pub(crate) section_limit_bytes: usize,
    #[arg(long, default_value_t = 25)]
    pub(crate) max_changes: usize,
    /// Prioritize high-signal regulatory/financial changes and sort metric deltas by |pct_change|.
    #[arg(long)]
    pub(crate) sort_by_impact: bool,
    /// Filter metric deltas whose absolute relative change is below this decimal ratio (e.g. 0.05 = 5%).
    #[arg(long)]
    pub(crate) min_pct_change: Option<f64>,
    #[arg(long)]
    pub(crate) include_amends: bool,
    /// Render clean human-readable Markdown tables instead of JSON.
    #[arg(long)]
    pub(crate) markdown: bool,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Args, Debug)]
pub(crate) struct CompareArgs {
    /// Comma-separated list of tickers, e.g. NVDA,AMD,AVGO.
    #[arg(long, value_delimiter = ',')]
    pub(crate) tickers: Vec<String>,
    /// Filing form filter: 10-K (annual), 10-Q (quarterly), or all.
    #[arg(long, default_value = "10-K")]
    pub(crate) form: String,
    #[arg(long)]
    pub(crate) unit: Option<String>,
    /// Optional comma-separated subset of metrics to compare.
    #[arg(long, value_delimiter = ',')]
    pub(crate) metrics: Vec<String>,
    /// Render clean human-readable Markdown tables instead of JSON.
    #[arg(long)]
    pub(crate) markdown: bool,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Args, Debug)]
pub(crate) struct DcfArgs {
    #[arg(long, conflicts_with = "cik")]
    pub(crate) ticker: Option<String>,
    #[arg(long)]
    pub(crate) cik: Option<u64>,
    #[arg(long, default_value = "10-K")]
    pub(crate) form: String,
    /// Optional base free cash flow override (USD).
    #[arg(long)]
    pub(crate) fcf: Option<f64>,
    /// Optional cash & equivalents override (USD).
    #[arg(long)]
    pub(crate) cash: Option<f64>,
    /// Optional total debt override (USD).
    #[arg(long)]
    pub(crate) total_debt: Option<f64>,
    /// Optional diluted shares outstanding override (auto-reads observed shares_diluted when omitted).
    #[arg(long)]
    pub(crate) shares: Option<f64>,
    /// Explicit forecast growth rate (decimal, e.g. 0.12 for 12%).
    #[arg(long)]
    pub(crate) growth_rate: Option<f64>,
    /// Perpetuity terminal growth rate (decimal, default 0.025).
    #[arg(long, default_value_t = 0.025)]
    pub(crate) terminal_growth: f64,
    /// Discount rate / WACC (decimal, default 0.10).
    #[arg(long, default_value_t = 0.10)]
    pub(crate) discount_rate: f64,
    /// Explicit forecast horizon in years (default 5).
    #[arg(long, default_value_t = 5)]
    pub(crate) years: usize,
    /// Render clean human-readable Markdown tables instead of JSON.
    #[arg(long)]
    pub(crate) markdown: bool,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Args, Debug)]
pub(crate) struct VerifyArgs {
    #[arg(long, conflicts_with = "cik")]
    pub(crate) ticker: Option<String>,
    #[arg(long)]
    pub(crate) cik: Option<u64>,
    #[arg(long, default_value = "10-K")]
    pub(crate) form: String,
    /// Free-text summary containing labeled financial figures (EN/ZH) to verify.
    #[arg(long)]
    pub(crate) text: Option<String>,
    /// Read draft text from a file path, or '-' to read from stdin.
    #[arg(long)]
    pub(crate) file: Option<String>,
    /// Optional JSON array of claims: [{"metric":"gross_margin","value":0.75}].
    #[arg(long)]
    pub(crate) claims_json: Option<String>,
    /// Matching tolerance in basis points (default 100 bps = 1%).
    #[arg(long, default_value_t = 100.0)]
    pub(crate) tolerance_bps: f64,
    /// Render clean human-readable Markdown tables instead of JSON.
    #[arg(long)]
    pub(crate) markdown: bool,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Args, Debug)]
pub(crate) struct TimelineArgs {
    #[arg(long, conflicts_with = "cik")]
    pub(crate) ticker: Option<String>,
    #[arg(long)]
    pub(crate) cik: Option<u64>,
    /// Optional comma-separated form filter (defaults to 10-K,10-Q,8-K,4,SC 13D,SC 13G).
    #[arg(long, value_delimiter = ',')]
    pub(crate) forms: Vec<String>,
    /// Only include events filed on or after YYYY-MM-DD.
    #[arg(long)]
    pub(crate) since: Option<chrono::NaiveDate>,
    #[arg(long, default_value_t = 30)]
    pub(crate) limit: usize,
    #[arg(long)]
    pub(crate) include_amends: bool,
    /// Render clean human-readable Markdown tables instead of JSON.
    #[arg(long)]
    pub(crate) markdown: bool,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}
