# sec-cli Roadmap

This roadmap tracks implemented SEC data sources, structured parsers, and major
agent/API milestones. Completed work is checked off and should stay linked to
real commands or modules in the repository.

## Done

- [x] SEC ticker to CIK mapping.
- [x] SEC submissions JSON filing metadata.
- [x] SEC CompanyFacts XBRL fact lookup.
- [x] 10-K / 10-Q financial statements builder.
- [x] Cross-form 10-K / 10-Q statement stitching into de-duplicated CompanyFacts time series.
- [x] Expanded standard concept alias catalog for broader statement rows and fact lookup aliases.
- [x] Standard concept mapping expanded beyond 100 common US-GAAP candidates across income statement, balance sheet, and cash-flow lines.
- [x] 10-K / 10-Q company-report topic table parser.
- [x] Source-backed financial metrics and secondary analysis from CompanyFacts.
- [x] Expanded SEC-derived metrics to 50+ profitability, growth, expense-intensity, cash-flow, liquidity, leverage, solvency, efficiency, asset-quality, and capital-return records.
- [x] Financial-health scores: Piotroski F-Score, Altman Z'' approximation, and Beneish M-Score approximation.
- [x] Financial trend Markdown report over SEC-derived metrics.
- [x] Inline XBRL streaming parser.
- [x] XBRL linkbase parser for presentation, calculation, definition, label, and schema attachments.
- [x] Filing-specific XBRL presentation tree renderer with depth, path, and role filters.
- [x] XBRL calculation-linkbase checks against same-accession CompanyFacts values.
- [x] XBRL statement renderer that combines presentation tree rows, same-accession CompanyFacts values, CompanyFacts label fallback, and calculation-check status.
- [x] HTML table extraction.
- [x] SEC complete submission document listing and document reading.
- [x] SEC filing text search with source snippets.
- [x] 10-K / 10-Q section extraction for common items.
- [x] Form 3/4/5 transaction parser.
- [x] Form 4 report summary parser for owners, signatures, footnotes, and net activity.
- [x] Form 13F-HR information table parser.
- [x] Form 13F-HR aggregate holdings.
- [x] Form 13F-HR quarter-over-quarter diff.
- [x] Form 13F-HR primary document summary parser.
- [x] 8-K event parser.
- [x] 8-K exhibit discovery and earnings-release classification.
- [x] Schedule 13D / 13G parser.
- [x] DEF 14A proxy statement parser.
- [x] S-1 / F-1 / 424B IPO and prospectus parser.
- [x] 20-F / 6-K / 40-F foreign issuer parser.
- [x] N-PORT / N-CSR / N-CEN fund disclosure parser.
- [x] N-PX / 497K / 24F-2NT fund voting, summary prospectus, and securities-sold notice parser.
- [x] SEC daily master index scanner for all-market filing monitoring.
- [x] SEC EDGAR Full-Text Search / EFTS global search CLI and HTTP endpoint.
- [x] Shared parser utilities, cache TTL policy, and hot-path parser performance cleanup.
- [x] Core utility test coverage for search, reports, output, filings, facts, storage, and parser dispatch.
- [x] Investor/fund/person resolver with LLM fallback and SEC validation.
- [x] Source-backed Markdown reports for insider activity, portfolio activity, and risk review.
- [x] Local JSON HTTP API for core SEC queries and parser endpoints.
- [x] Stdio MCP adapter for core SEC agent tools.
- [x] Expanded MCP tools for daily index, EFTS, documents, sections, iXBRL, tables, proxy, prospectus, foreign issuer, funds, Form 4, 8-K, Schedule 13D/G, 13F, and Markdown reports.
- [x] Local SEC identity config and shell completion generation.
- [x] Terminal table and CSV output modes.
- [x] Arrow IPC / Parquet export layer for filings, facts, statements, stitched statements, metrics, and scores.
- [x] Bulk filing document archive / offline mode with manifest files and primary-document filtering.
- [x] Agent-ready research packet workflow combining filings, sections, metrics, scores, sources, and next commands.
- [x] Agent-pack exposed through CLI, local HTTP API, and stdio MCP.
- [x] Concurrent `agent-pack` section fetching, filing-form-aware metrics/scores (`10-K` / `10-Q`), `status` (`complete` / `partial`), `warnings`, and structured MCP `next_calls`.
- [x] Upgraded MCP server: `ping`, `initialize.instructions`, tool-level `isError: true`, UTF-8 safe `max_reply_bytes` truncation, async non-blocking bounded-concurrency stdio with `panic = "unwind"` task isolation, and optional HTTP Streamable MCP (`--listen`, Host validation, exact `--cors-origin`).
- [x] Zero-friction agent onboarding: `sec mcp setup` (auto-detects Claude Code, Claude Desktop, Cursor, OpenCode, Antigravity with `--print` and `.bak` backup) and `skills/sec/SKILL.md`.
- [x] Cross-period filing diff (`sec diff` / `/v1/diff` / `sec_diff`) for paragraph-level Risk Factors / MD&A changes plus metric and health-score deltas.
- [x] Multi-company peer comparison (`sec compare` / `/v1/compare` / `sec_compare`) with concurrent ticker execution and per-company partial status.
- [x] Deterministic DCF valuation (`sec dcf` / `/v1/dcf` / `sec_dcf`) with 3×3 sensitivity grid and explicit `observed` vs `assumed` provenance.
- [x] Anti-hallucination claim verifier (`sec verify` / `/v1/verify` / `sec_verify`) supporting English/Chinese text extraction and structured JSON claims.
- [x] Offline end-to-end integration tests (`tests/mcp_protocol.rs`, `tests/cli_offline.rs`).
- [x] Dedicated Markdown/table renderers (`src/sec/present.rs`) for `compare`, `diff`, `dcf` (including 3×3 sensitivity matrix), `verify`, and `timeline` (`--markdown` and `--output table`).
- [x] `sec verify --file <PATH>` (`-` for stdin), `sec diff --sort-by-impact` / `--min-pct-change`, `sec timeline`, `sec doctor` (`--offline`), and `sec cache stats | prune | clear`.
- [x] Sanitized SEC fixture regression tests (`tests/fixtures/`, `tests/regressions.rs`).
- [x] Security posture: `unsafe_code = "deny"`, `panic = "unwind"`, `deny.toml`, and `SECURITY.md`.
- [x] Typed SEC submissions/companyfacts response DTOs.
- [x] Mockable LLM resolver and cache-store abstractions.
- [x] Centralized disclosure name patterns for auditors and underwriters.
- [x] Cross-platform CI for Linux amd64/i686/arm64/arm32, Windows amd64, and macOS arm64.

## Planned

- [ ] Keep expanding higher-level workflows as real use cases appear.

## Suggested Implementation Order

1. Use live research tasks to decide the next workflow instead of adding abstract surface area.

## Completion Rule

For each major feature:

1. Implement the parser/query/report surface.
2. Add focused tests.
3. Update `README.md`, `README.zh-CN.md`, and this roadmap.
4. Run `cargo fmt`, `cargo test`, and `cargo check`.
5. Commit the feature separately.
