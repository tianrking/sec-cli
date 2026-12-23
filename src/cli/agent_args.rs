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
    #[arg(long)]
    pub(crate) include_amends: bool,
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
    /// Optional diluted shares outstanding for per-share implied value.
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
    /// Optional JSON array of claims: [{"metric":"gross_margin","value":0.75}].
    #[arg(long)]
    pub(crate) claims_json: Option<String>,
    /// Matching tolerance in basis points (default 100 bps = 1%).
    #[arg(long, default_value_t = 100.0)]
    pub(crate) tolerance_bps: f64,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}
