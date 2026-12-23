<div align="center">

# sec-cli

**The SEC filings & financial evidence engine built for AI agents.**
Every number traces back to the original XBRL fact, accession number, and SEC filing URL.

[![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![CI](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml)
[![Release](https://github.com/tianrking/sec-cli/actions/workflows/release.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/release.yml)
[![SEC EDGAR](https://img.shields.io/badge/Data-SEC%20EDGAR-1f6feb)](https://www.sec.gov/edgar)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![中文](https://img.shields.io/badge/文档-中文-d93025)](README.zh-CN.md)

[Quickstart](#30-second-quickstart) · [Workflows](#core-workflows) · [Architecture](#architecture) · [Trust Model](#trust--provenance-model) · [Security](SECURITY.md) · [CLI Reference](docs/CLI_REFERENCE.md)

</div>

---

<p align="center">
  <img src="assets/demo.gif" alt="sec-cli live demo: peer compare, 10-K sentence diff, deterministic DCF, and claim verification" width="880" />
</p>

`sec-cli` is a fast, read-only, single-binary Rust engine for querying SEC EDGAR filings, diffing 10-K/10-Q narratives across periods, comparing peer financials, running deterministic DCF math, and verifying LLM-drafted numbers against official XBRL facts — over **CLI**, **local HTTP API**, or **MCP**.

## Why `sec-cli`?

| Capability | `sec-cli` | Raw LLM / Web Search | Typical Python Script |
| --- | :---: | :---: | :---: |
| Exact `accession` + `fact_id` + `source_url` provenance | Yes | Often missing | Partial |
| Deterministic Rust ratios, scores, DCF & claim verifier | Yes | Mental math / hallucination risk | Often manual |
| Cross-period 10-K / 10-Q paragraph diff + metric deltas | Yes | Context overflow / brittle | Custom glue needed |
| One-command MCP setup (`claude-code`, `cursor`, `opencode`, `antigravity`) | Yes | N/A | Manual JSON wiring |
| Bounded MCP reply budget (`max_reply_bytes`) & `isError: true` | Yes | N/A | Rarely built-in |
| Zero runtime deps (single binary, `unsafe_code = "deny"`) | Yes | N/A | Requires Python env |

## 30-Second Quickstart

### 1. Install

```bash
# Build from source (Rust 2024 edition)
cargo install --git https://github.com/tianrking/sec-cli
```

<details>
<summary><b>Download prebuilt binary (macOS / Linux / Windows)</b></summary>

Grab the latest archive from [Releases](https://github.com/tianrking/sec-cli/releases/latest):

```bash
# macOS (Apple Silicon)
curl -fL https://github.com/tianrking/sec-cli/releases/latest/download/sec-cli-aarch64-apple-darwin.tar.gz | tar -xz

# Linux (x86_64)
curl -fL https://github.com/tianrking/sec-cli/releases/latest/download/sec-cli-x86_64-unknown-linux-gnu.tar.gz | tar -xz
```

</details>

### 2. Configure your SEC EDGAR identity

SEC requires a descriptive `User-Agent` header on all EDGAR requests:

```bash
sec config set-identity "Your Name your.email@example.com"
```

### 3. Connect your AI Agent in one command

```bash
# Preview changes without modifying any file
sec mcp setup --print --clients cursor

# Auto-configure all detected clients (Claude Code, Claude Desktop, Cursor, OpenCode, Antigravity)
sec mcp setup
```

Existing conflicting entries are never overwritten unless you pass `--force` (and a `.bak` backup is always created first). Pair it with [`skills/sec/SKILL.md`](skills/sec/SKILL.md) to guide tool selection and citations.

<details>
<summary><b>Sample <code>sec mcp setup --print --clients cursor</code> output</b></summary>

```json
{
  "mode": "print",
  "binary": "/path/to/sec",
  "entry": {
    "args": ["mcp", "--identity", "Your Name you@example.com"],
    "command": "/path/to/sec"
  },
  "results": [
    {
      "client": "cursor",
      "config_path": "~/.cursor/mcp.json",
      "status": "would_write",
      "backup_path": null,
      "detail": "would configure mcpServers.sec-cli in ~/.cursor/mcp.json"
    }
  ]
}
```

</details>

## Core Workflows

```bash
# 1. Cross-period 10-K / 10-Q diff (Risk Factors & MD&A paragraph changes + metric/score deltas)
sec diff --ticker NVDA --form 10-K --sections risk-factors,mda --pretty

# 2. Multi-company peer comparison (concurrent, partial-safe, full provenance)
sec compare --tickers NVDA,AMD,AVGO --form 10-K --pretty

# 3. Deterministic DCF valuation (auto-seeds observed FCF, cash, debt & diluted shares + 3×3 sensitivity)
sec dcf --ticker NVDA --discount-rate 0.10 --terminal-growth 0.025 --pretty

# 4. Anti-hallucination claim verification (text, --file, stdin '-', or JSON claims)
cat report.md | sec verify --ticker NVDA --file - --markdown

# 5. Company event timeline (10-K / 10-Q / 8-K / Form 4 / Schedule 13D/G in one view)
sec timeline --ticker NVDA --since 2025-01-01 --limit 20 --markdown

# 6. One-shot agent research packet (concurrent sections, form-aware metrics, status & next_calls)
sec agent-pack --ticker AAPL --form 10-Q --sections risk-factors,mda --pretty
```

### Example Prompts After Setup

- *"Compare NVIDIA's latest 10-K against the previous year: what Risk Factors were added or removed, and how did margins and FCF change? Cite accession numbers and source URLs."*
- *"Compare NVDA, AMD, and AVGO side-by-side on revenue growth, gross margin, operating margin, ROIC, and Piotroski F-Score."*
- *"Run a deterministic DCF for AAPL at 9% and 10% WACC. Separate observed SEC inputs from assumed parameters."*
- *"Verify every numeric claim in this earnings summary against official SEC filings."*

## Architecture

```mermaid
flowchart LR
    EDGAR["SEC EDGAR\n(data/www/efts.sec.gov)"] -->|"rate-limited\nread-only HTTPS"| Core["sec-cli (Rust 2024)\nCache 0700/0600 · XBRL/HTML Parsers\nDeterministic Math & Diff"]
    Core --> CLI["CLI\njson / csv / table / parquet"]
    Core --> API["Local HTTP API\n127.0.0.1:8716"]
    Core --> MCP["MCP Server\nasync stdio / HTTP :8717"]
    MCP --> Agents["Claude Code · Claude Desktop\nCursor · OpenCode · Antigravity"]
```

<details>
<summary><b>HTTP Streamable MCP & local API server options</b></summary>

```bash
# HTTP Streamable MCP (loopback Host check; --cors-origin must be an exact origin, never '*')
sec mcp --listen 127.0.0.1:8717 --max-reply-bytes 32768

# Local JSON HTTP API (default 127.0.0.1:8716; includes /v1/agent-pack, /v1/diff, /v1/compare, /v1/dcf, /v1/verify)
sec serve --host 127.0.0.1 --port 8716
```

</details>

## Trust & Provenance Model

| Layer | Meaning | Examples |
| --- | --- | --- |
| **Observed** | Directly reported by SEC EDGAR submissions / CompanyFacts XBRL | Revenue, Net Income, Cash, Total Debt, 10-K/10-Q excerpts |
| **Computed** | Deterministic Rust formula derived strictly from observed facts | Margins, FCF, ROIC, Piotroski F-Score, DCF EV |
| **Assumed** | Model parameter supplied by the user or an explicit default | WACC (`discount_rate`), `terminal_growth`, override `growth_rate` |

## Coverage at a Glance

| Domain | Commands |
| --- | --- |
| **Company & XBRL** | `filings`, `facts`, `statements`, `stitch`, `metrics`, `scores`, `ixbrl`, `xbrl-links`, `xbrl-tree`, `xbrl-calc`, `xbrl-statement`, `tables`, `company-report` |
| **Research & Verification** | `agent-pack`, `diff`, `compare`, `dcf`, `verify`, `timeline`, `report`, `archive`, `export` |
| **Events & Ownership** | `8k`, `8k-exhibits`, `form4`, `form4-summary`, `13d` / `13g`, `13f`, `13f-aggregate`, `13f-diff`, `13f-summary`, `resolve` |
| **Discovery & Special Filings** | `daily`, `efts`, `search`, `section`, `docs`, `doc`, `proxy`, `prospectus`, `foreign`, `fund` |
| **System & Diagnostics** | `doctor`, `cache`, `config`, `mcp setup`, `completions`, `serve` |

Every flag, output format, and parser detail is documented in [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md).

## Security & Reliability

- **Read-only by design**: Public SEC EDGAR reads only — no trading, no brokerage credentials.
- **Safety hardening**: Workspace-wide `unsafe_code = "deny"`, `panic = "unwind"` per-task isolation in MCP/HTTP mode, and Unix `0o700` dir / `0o600` file permissions on config, cache, and written MCP client configs.
- **MCP resilience**: Async non-blocking stdio, bounded concurrency, `ping`, `isError: true` tool errors, UTF-8 safe `max_reply_bytes` truncation, and loopback `Host` header validation.
- **Prompt-injection posture**: Raw filing text is treated strictly as untrusted data; see [`SECURITY.md`](SECURITY.md) and [`deny.toml`](deny.toml).

## Reproducible Benchmarks

We do not publish fabricated benchmark numbers. Run the harness locally with your own SEC identity:

```bash
cargo build --release --locked
python3 scripts/bench_compare.py --ticker NVDA --runs 3 --include-edgartools
```

Measures cold-cache vs warm-cache latency, stdout bytes, and peak RSS (`--include-edgartools` compares against Python `edgartools` when installed).

## Documentation & License

- [`docs/USAGE.md`](docs/USAGE.md) — Practical step-by-step guide with real verified workflows
- [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md) — Complete CLI flags and examples
- [`skills/sec/SKILL.md`](skills/sec/SKILL.md) — Agent tool-selection and citation skill
- [`SECURITY.md`](SECURITY.md) — Threat model, permissions, and vulnerability reporting
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — Completed milestones and planned work
- [`deny.toml`](deny.toml) — Dependency advisory, source, and license policy

Released under the [MIT License](LICENSE).
