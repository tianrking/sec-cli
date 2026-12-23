pub mod agent;
pub mod archive;
pub mod client;
pub mod company;
pub mod compare;
pub mod concepts;
pub mod daily;
pub mod diff;
pub mod documents;
pub mod edgar;
pub mod efts;
pub mod export;
pub mod finance;
pub mod foreign;
pub mod funds;
pub mod http;
pub mod ixbrl;
pub mod llm;
pub mod metrics;
pub mod models;
pub mod output;
pub mod parsers;
pub mod pipeline;
pub mod present;
pub mod prospectus;
pub mod proxy;
pub mod registry;
pub mod reports;
pub mod resolve;
pub mod search;
pub mod sections;
pub mod statements;
pub mod storage;
pub mod tables;
pub mod timeline;
pub(crate) mod utils;
pub mod xbrl;

pub use client::SecClient;
pub use compare::{CompareCompanyRecord, CompareQuery, CompareReport};
pub use diff::{FilingDiffQuery, FilingDiffReport, ParagraphChange, SectionDiffRecord};
pub use edgar::accession_text_url;
pub use export::{ExportFormat, export_records};
pub use finance::{
    DcfInputs, DcfQuery, DcfReport, NumericClaim, VerifyQuery, VerifyReport, compute_dcf,
    extract_claims_from_text, verify_claims_against_records,
};
pub use models::StitchedStatementRecord;
pub use models::{
    AgentPackQuery, ArchiveManifestRecord, ArchiveQuery, CompanyReportQuery, DailyIndexQuery,
    DocumentQuery, DocumentReadQuery, EftsSearchQuery, EightKExhibitQuery, EightKQuery, FactQuery,
    FilingQuery, ForeignIssuerQuery, Form4Query, FundDisclosureQuery, HealthScoreQuery,
    HtmlTableQuery, InlineXbrlQuery, MetricsQuery, OutputMode, ParseQuery, ProspectusQuery,
    ProxyQuery, ReportQuery, Schedule13Query, SearchQuery, SectionQuery, StatementQuery,
    StatementStitchQuery, ThirteenFQuery, XbrlCalculationQuery, XbrlLinkbaseQuery,
    XbrlStatementQuery, XbrlTreeQuery,
};
pub use models::{DailyFilingRecord, EftsSearchRecord};
pub use models::{
    FinancialMetricRecord, HealthScoreRecord, HealthScoreSignalRecord, MetricComponentRecord,
};
pub use output::print_records;
pub use registry::supported_parsers;
pub use reports::ReportKind;
pub use search::find_matches;
pub use storage::{
    CacheCleanupResult, CacheStats, cache_stats, clear_cache, prune_cache,
    resolve_default_cache_dir,
};
pub use timeline::{TimelineEvent, TimelineQuery, TimelineReport};
