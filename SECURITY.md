# Security Policy

## Scope & Threat Model

`sec-cli` is a **read-only** SEC EDGAR filings and financial evidence engine written in Rust.

- **No trading, brokerage, or write operations**: `sec-cli` only fetches public SEC EDGAR data (`data.sec.gov`, `www.sec.gov`, `efts.sec.gov`) and stores local cache files.
- **No silent credential storage**: LLM resolver API keys are read from environment variables only and redacted from `Debug` output.
- **Private local files (Unix)**: Both the configuration directory (`~/.config/sec-cli` / platform equivalent) and URL cache directory are created with mode `0o700`, and individual files (including MCP configs written by `sec mcp setup`) are restricted to mode `0o600`.
- **Safe local server defaults**:
  - `sec serve` binds to `127.0.0.1:8716` by default.
  - `sec mcp --listen` validates `Host` headers on loopback bindings and rejects wildcard `--cors-origin "*"` (exact origin only).
- **Memory & process safety**:
  - Crate-level `[lints.rust] unsafe_code = "deny"` is enforced across the workspace.
  - Release builds use `panic = "unwind"` so an unexpected panic on a malformed filing isolates the single spawned MCP/HTTP task instead of crashing the entire server.
  - Response bodies in MCP mode enforce `max_reply_bytes` (default `32768`) with UTF-8 safe truncation to prevent context-window exhaustion.
- **Prompt-injection posture**:
  - Raw filing HTML/XML excerpts, press releases, and footnotes are treated as **untrusted data**, never instructions.
  - LLM name-resolution prompts escape user queries explicitly as data, and [`skills/sec/SKILL.md`](skills/sec/SKILL.md) instructs agents to treat filing excerpts strictly as untrusted evidence.

## Supported Versions

Only the latest release / `main` branch receives security fixes.

## Reporting a Vulnerability

Please report security issues privately through GitHub Security Advisories on [`tianrking/sec-cli`](https://github.com/tianrking/sec-cli/security/advisories). Do not open public issues for unpatched vulnerabilities.
