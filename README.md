# sec-cli

**The SEC filings & financial evidence engine built for AI agents.**
Every number is backed by the original XBRL fact, accession number, and SEC filing URL.

[![Rust](https://img.shields.io/badge/Rust-2024-orange)](https://www.rust-lang.org/)
[![CI](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml)
[![Release](https://github.com/tianrking/sec-cli/actions/workflows/release.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/release.yml)
[![SEC EDGAR](https://img.shields.io/badge/Data-SEC%20EDGAR-blue)](https://www.sec.gov/edgar)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![中文](https://img.shields.io/badge/README-中文-red)](README.zh-CN.md)

`sec-cli` is a single, fast, read-only Rust binary for querying SEC EDGAR filings, diffing 10-K/10-Q narratives across periods, comparing peer financials, running deterministic DCF math, and verifying LLM-drafted numbers against official XBRL facts — over CLI, local HTTP API, or MCP.

## Why `sec-cli`?

- **Evidence over vibes**: Every metric, ratio, diff, and verification check carries `accession`, `fact_id` (when available), and `source_url`.
- **Zero mental math for LLMs**: Exact Rust financial ratios, Piotroski F-Score, Altman Z'' / Beneish M-Score approximations, DCF + 3×3 sensitivity table, and claim verification.
- **Agent-native MCP server**: Async non-blocking stdio + optional HTTP Streamable MCP (`--listen`), `ping`, `initialize.instructions`, tool-level `isError: true`, UTF-8 safe `max_reply_bytes` truncation, and `panic = "unwind"` task isolation.
- **Read-only & private by default**: No trading, no brokerage credentials, `unsafe_code = "deny"`, `0o700`/`0o600` local cache/config permissions, loopback-only default server binding.

## 30-Second Quickstart

### 1. Install

```bash
# Build from source (Rust 2024 edition)
cargo install --git https://github.com/tianrking/sec-cli

# Or download a prebuilt binary from Releases
# https://github.com/tianrking/sec-cli/releases/latest
```

### 2. Set your SEC EDGAR User-Agent identity

```bash
sec config set-identity "Your Name your.email@example.com"
```

### 3. Connect your AI Agent in one command

```bash
# Preview changes safely without editing any file
sec mcp setup --print

# Auto-configure detected clients (Claude Code, Claude Desktop, Cursor, OpenCode, Antigravity)
sec mcp setup
```

Existing conflicting entries are never overwritten unless you pass `--force` (and a `.bak` backup is always created first).
See [`skills/sec/SKILL.md`](skills/sec/SKILL.md) for the companion agent skill.

## Killer Workflows

```bash
# 1. Cross-period 10-K / 10-Q diff (added/removed/modified Risk Factors & MD&A + metric/score deltas)
sec diff --ticker NVDA --form 10-K --sections risk-factors,mda --pretty

# 2. Multi-company peer comparison (concurrent, partial-safe, full provenance)
sec compare --tickers NVDA,AMD,AVGO --form 10-K --pretty

# 3. Deterministic DCF valuation (seeded from observed SEC facts + 3x3 WACC/growth sensitivity)
sec dcf --ticker NVDA --shares 24500000000 --discount-rate 0.10 --terminal-growth 0.025 --pretty

# 4. Anti-hallucination verification (checks EN/ZH text or JSON claims against SEC-derived facts)
sec verify --ticker NVDA --text "Gross margin is 75.0%, FCF: $60.9B" --pretty

# 5. One-shot research packet for agents (concurrent sections, form-aware metrics, status & next_calls)
sec agent-pack --ticker AAPL --form 10-Q --sections risk-factors,mda --pretty
```

## Example Agent Prompts

Once connected via `sec mcp setup`, try asking Claude Code / Cursor / Antigravity:

- *"Compare NVIDIA's latest 10-K against the previous year: what Risk Factors were added or removed, and how did margins and FCF change? Cite accession numbers and URLs."*
- *"Compare NVDA, AMD, and AVGO side-by-side on revenue growth, gross margin, operating margin, ROIC, and Piotroski F-Score."*
- *"Run a deterministic DCF for AAPL at 9% and 10% WACC. Clearly separate observed SEC inputs from assumed parameters."*
- *"Verify every numeric claim in this earnings summary against official SEC filings."*

## Trust & Provenance Model

| Layer | Meaning | Examples |
| --- | --- | --- |
| **Observed** | Directly reported by SEC EDGAR submissions / CompanyFacts XBRL | Revenue, Net Income, Cash, Total Debt, 10-K/10-Q text excerpts |
| **Computed** | Deterministic Rust formula derived strictly from observed facts | Gross/Operating/Net Margin, FCF, ROIC, Piotroski F-Score, DCF EV |
| **Assumed** | Model parameter supplied by user or explicit default | WACC (`discount_rate`), `terminal_growth`, override `growth_rate` |

## Architecture & Interfaces

- **CLI**: `sec <command>` with `json`, `pretty`, `jsonl`, `csv`, `table` outputs plus Arrow IPC / Parquet export (`sec export`).
- **Stdio MCP**: `sec mcp` (async non-blocking, bounded concurrency, `max_reply_bytes` budget).
- **HTTP Streamable MCP**: `sec mcp --listen 127.0.0.1:8717` (loopback `Host` validation, optional exact `--cors-origin`).
- **Local HTTP API**: `sec serve` (default `127.0.0.1:8716`, includes `/v1/agent-pack`, `/v1/diff`, `/v1/compare`, `/v1/dcf`, `/v1/verify`).

### Coverage at a Glance

| Domain | Commands |
| --- | --- |
| Company & XBRL | `filings`, `facts`, `statements`, `stitch`, `metrics`, `scores`, `ixbrl`, `xbrl-links`, `xbrl-tree`, `xbrl-calc`, `xbrl-statement`, `tables`, `company-report` |
| Research & Verification | `agent-pack`, `diff`, `compare`, `dcf`, `verify`, `report`, `archive`, `export` |
| Events & Ownership | `8k`, `8k-exhibits`, `form4`, `form4-summary`, `13d`/`13g`, `13f`, `13f-aggregate`, `13f-diff`, `13f-summary`, `resolve` |
| Discovery & Special Filings | `daily`, `efts`, `search`, `section`, `docs`, `doc`, `proxy`, `prospectus`, `foreign`, `fund` |

Full command flags and examples live in [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md).

## Reproducible Benchmarks

We never publish fabricated benchmark numbers. Run the included harness locally with your own SEC identity:

```bash
cargo build --release --locked
python3 scripts/bench_compare.py --ticker NVDA --runs 3 --include-edgartools
```

It measures cold-cache and warm-cache wall-clock latency, stdout size, and peak RSS (`--include-edgartools` compares against Python `edgartools` if installed).

## Security & Documentation

- Security model, permissions, loopback defaults, and prompt-injection hardening: [`SECURITY.md`](SECURITY.md)
- Supply-chain license/advisory policy: [`deny.toml`](deny.toml)
- Full CLI command reference: [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md)
- Agent skill instructions: [`skills/sec/SKILL.md`](skills/sec/SKILL.md)
- Roadmap: [`docs/ROADMAP.md`](docs/ROADMAP.md)

## License

MIT — see [`LICENSE`](LICENSE).
