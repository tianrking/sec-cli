use chrono::NaiveDate;
use clap::{Args, Subcommand, ValueEnum};
use sec_cli::sec::OutputMode;

#[derive(Args, Debug)]
pub(crate) struct DailyArgs {
    /// SEC daily index date. Defaults to the latest weekday in UTC.
    #[arg(long)]
    pub(crate) date: Option<NaiveDate>,
    /// Exact form type, for example 8-K, 10-K, 13F-HR, N-PX.
    #[arg(long)]
    pub(crate) form: Option<String>,
    /// Case-insensitive company-name substring filter.
    #[arg(long)]
    pub(crate) company: Option<String>,
    #[arg(long, default_value_t = 100)]
    pub(crate) limit: usize,
    #[arg(long)]
    pub(crate) include_amends: bool,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Args, Debug)]
pub(crate) struct EftsArgs {
    #[arg(long, conflicts_with = "cik")]
    pub(crate) ticker: Option<String>,
    #[arg(long)]
    pub(crate) cik: Option<u64>,
    #[arg(long)]
    pub(crate) query: String,
    #[arg(long, value_delimiter = ',')]
    pub(crate) form: Vec<String>,
    #[arg(long)]
    pub(crate) from: Option<NaiveDate>,
    #[arg(long)]
    pub(crate) to: Option<NaiveDate>,
    #[arg(long, default_value_t = 20)]
    pub(crate) limit: usize,
    #[arg(long)]
    pub(crate) jsonl: bool,
    #[arg(long)]
    pub(crate) pretty: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum OutputArg {
    Json,
    Pretty,
    Jsonl,
    Csv,
    Table,
}

impl From<OutputArg> for OutputMode {
    fn from(output: OutputArg) -> Self {
        match output {
            OutputArg::Json => OutputMode::Json,
            OutputArg::Pretty => OutputMode::PrettyJson,
            OutputArg::Jsonl => OutputMode::JsonLines,
            OutputArg::Csv => OutputMode::Csv,
            OutputArg::Table => OutputMode::Table,
        }
    }
}

#[derive(Args, Debug)]
pub(crate) struct ServeArgs {
    #[arg(long, default_value = "127.0.0.1")]
    pub(crate) host: String,
    #[arg(long, default_value_t = 8716)]
    pub(crate) port: u16,
}

#[derive(Args, Debug)]
pub(crate) struct McpArgs {
    /// Run optional HTTP Streamable MCP mode on host:port (loopback default recommended, e.g. 127.0.0.1:8717).
    #[arg(long)]
    pub(crate) listen: Option<String>,
    /// Optional exact CORS origin allowed in HTTP MCP mode (never '*').
    #[arg(long)]
    pub(crate) cors_origin: Option<String>,
    /// Default maximum UTF-8 reply bytes for MCP tool results.
    #[arg(long, default_value_t = sec_cli::mcp::DEFAULT_MAX_REPLY_BYTES)]
    pub(crate) max_reply_bytes: usize,
    #[command(subcommand)]
    pub(crate) command: Option<McpCommand>,
}

#[derive(Subcommand, Debug)]
pub(crate) enum McpCommand {
    /// Auto-detect and configure MCP clients (Claude Code, Claude Desktop, Cursor, OpenCode, Antigravity).
    Setup(McpSetupArgs),
}

#[derive(Args, Debug)]
pub(crate) struct McpSetupArgs {
    /// Preview planned changes without modifying any client config file.
    #[arg(long)]
    pub(crate) print: bool,
    /// Overwrite an existing conflicting sec-cli entry (after creating a .bak backup).
    #[arg(long)]
    pub(crate) force: bool,
    /// Comma-separated client list (claude-code,claude-desktop,cursor,opencode,antigravity).
    #[arg(long, value_delimiter = ',')]
    pub(crate) clients: Vec<String>,
}
