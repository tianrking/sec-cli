<div align="center">

# sec-cli

**为 AI Agent 打造的 SEC 财报与金融证据引擎。**
每一个数字都可追溯到原始 XBRL Fact、accession 编号和 SEC Filing URL。

[![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![CI](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml)
[![Release](https://github.com/tianrking/sec-cli/actions/workflows/release.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/release.yml)
[![SEC EDGAR](https://img.shields.io/badge/Data-SEC%20EDGAR-1f6feb)](https://www.sec.gov/edgar)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![English](https://img.shields.io/badge/Docs-English-2563eb)](README.md)

[快速上手](#30-秒快速上手) · [核心工作流](#核心工作流) · [架构](#架构) · [可信度模型](#可信度分层trust-model) · [安全](SECURITY.md) · [完整命令](docs/CLI_REFERENCE.md)

</div>

---

<p align="center">
  <img src="assets/demo.gif" alt="sec-cli 实测演示：同行对比、10-K 句子级 Diff、确定性 DCF 与防幻觉数字核验" width="880" />
</p>

`sec-cli` 是一个只读、极速的单文件 Rust 工具，用于查询 SEC EDGAR 财报、跨期对比 10-K/10-Q 文本与指标变化、横向对比多家同行公司、运行确定性 DCF 估值计算，并校验 AI 草稿中的财务数字是否与官方 XBRL 事实一致。支持 **CLI**、**本地 HTTP API** 和 **MCP** 三种接入方式。

## 为什么选择 `sec-cli`？

| 能力 | `sec-cli` | 裸 LLM / 网页搜索 | 常见 Python 脚本 |
| --- | :---: | :---: | :---: |
| 精确 `accession` + `fact_id` + `source_url` 溯源 | ✅ | 经常缺失 | 部分支持 |
| Rust 确定性指标、健康分、DCF 与数字核验 | ✅ | 易心算幻觉 | 多需手写 |
| 10-K / 10-Q 跨期段落 Diff 与指标归因 | ✅ | 易撑爆上下文 | 需自行拼接 |
| 一键 MCP 接入（`claude-code`、`cursor`、`opencode`、`antigravity`） | ✅ | 不适用 | 需手动改 JSON |
| MCP 输出字节预算（`max_reply_bytes`）与 `isError: true` | ✅ | 不适用 | 很少内置 |
| 零运行时依赖（单文件，`unsafe_code = "deny"`） | ✅ | 不适用 | 依赖 Python 环境 |

## 30 秒快速上手

### 1. 安装

```bash
# 从源码构建安装（Rust 2024 edition）
cargo install --git https://github.com/tianrking/sec-cli
```

<details>
<summary><b>下载预编译二进制（macOS / Linux / Windows）</b></summary>

前往 [Releases](https://github.com/tianrking/sec-cli/releases/latest) 下载最新压缩包：

```bash
# macOS (Apple Silicon)
curl -fL https://github.com/tianrking/sec-cli/releases/latest/download/sec-cli-aarch64-apple-darwin.tar.gz | tar -xz

# Linux (x86_64)
curl -fL https://github.com/tianrking/sec-cli/releases/latest/download/sec-cli-x86_64-unknown-linux-gnu.tar.gz | tar -xz
```

</details>

### 2. 配置 SEC EDGAR 身份标识

SEC 要求所有 EDGAR 请求携带合法的 `User-Agent` 身份信息：

```bash
sec config set-identity "Your Name your.email@example.com"
```

### 3. 一键接入 AI Agent

```bash
# 预览将要修改的配置，不写入磁盘
sec mcp setup --print --clients cursor

# 自动探测并配置 Claude Code / Claude Desktop / Cursor / OpenCode / Antigravity
sec mcp setup
```

若目标配置中已存在不同的 `sec-cli` 条目，默认不会覆盖；仅在显式传入 `--force` 时才会先创建 `.bak` 备份再更新。配套 Agent Skill 位于 [`skills/sec/SKILL.md`](skills/sec/SKILL.md)。

<details>
<summary><b><code>sec mcp setup --print --clients cursor</code> 输出示例</b></summary>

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

## 核心工作流

```bash
# 1. 财报跨期 Diff（Risk Factors / MD&A 新增、删除、修改段落 + 指标与健康分变化）
sec diff --ticker NVDA --form 10-K --sections risk-factors,mda --pretty

# 2. 多公司横向对比（并发执行、单公司失败不影响整体、保留来源引用）
sec compare --tickers NVDA,AMD,AVGO --form 10-K --pretty

# 3. 确定性 DCF 估值（自动读取 FCF/现金/债务/稀释股本，输出 3×3 敏感性矩阵与 observed/assumed 来源标签）
sec dcf --ticker NVDA --discount-rate 0.10 --terminal-growth 0.025 --pretty

# 4. 防幻觉数字核验（支持 --text、--file、管道 '-' 或 JSON claims + --markdown 渲染）
cat report.md | sec verify --ticker NVDA --file - --markdown

# 5. 公司事件时间轴（10-K / 10-Q / 8-K / Form 4 / Schedule 13D/G 一条时间线看清）
sec timeline --ticker NVDA --since 2025-01-01 --limit 20 --markdown

# 6. 一键研究包（并发拉取章节、按 10-K/10-Q 匹配口径、返回 status 与结构化 next_calls）
sec agent-pack --ticker AAPL --form 10-Q --sections risk-factors,mda --pretty
```

### 接入后可以直接问 Agent

- *“对比 NVIDIA 最新 10-K 和上一期，Risk Factors 新增/删除了哪些内容？毛利率和自由现金流变化如何？请附上 accession 和 source_url。”*
- *“横向对比 NVDA、AMD、AVGO 的营收增速、毛利率、营业利润率、ROIC 和 Piotroski F-Score。”*
- *“用 9% 和 10% 的 WACC 给 AAPL 跑一份确定性 DCF，明确区分来自 SEC 的观测值与模型假设值。”*
- *“核验这段财报总结里的所有财务数字是否与官方 SEC 财报一致。”*

## 架构

```mermaid
flowchart LR
    EDGAR["SEC EDGAR\n(data/www/efts.sec.gov)"] -->|"限速只读\nHTTPS"| Core["sec-cli (Rust 2024)\n缓存 0700/0600 · XBRL/HTML 解析\n确定性财务计算与 Diff"]
    Core --> CLI["CLI\njson / csv / table / parquet"]
    Core --> API["本地 HTTP API\n127.0.0.1:8716"]
    Core --> MCP["MCP Server\n异步 stdio / HTTP :8717"]
    MCP --> Agents["Claude Code · Claude Desktop\nCursor · OpenCode · Antigravity"]
```

<details>
<summary><b>HTTP Streamable MCP 与本地 API 启动选项</b></summary>

```bash
# HTTP Streamable MCP（回环 Host 校验；--cors-origin 仅允许精确来源，禁止 '*'）
sec mcp --listen 127.0.0.1:8717 --max-reply-bytes 32768

# 本地 JSON HTTP API（默认 127.0.0.1:8716，提供 /v1/agent-pack、/v1/diff、/v1/compare、/v1/dcf、/v1/verify）
sec serve --host 127.0.0.1 --port 8716
```

</details>

## 可信度分层（Trust Model）

| 层级 | 含义 | 示例 |
| --- | --- | --- |
| **Observed（观测值）** | 直接来自 SEC EDGAR submissions / CompanyFacts XBRL | 营收、净利润、现金、总债务、10-K/10-Q 原文节选 |
| **Computed（计算值）** | 由 Rust 根据观测值确定的公式计算得出 | 毛利率/净利率、FCF、ROIC、Piotroski F-Score、DCF EV |
| **Assumed（假设值）** | 由用户传入或显式默认值的模型参数 | WACC（`discount_rate`）、`terminal_growth`、自定义 `growth_rate` |

## 功能覆盖一览

| 领域 | 命令 |
| --- | --- |
| **公司与 XBRL** | `filings`, `facts`, `statements`, `stitch`, `metrics`, `scores`, `ixbrl`, `xbrl-links`, `xbrl-tree`, `xbrl-calc`, `xbrl-statement`, `tables`, `company-report` |
| **研究与核验** | `agent-pack`, `diff`, `compare`, `dcf`, `verify`, `timeline`, `report`, `archive`, `export` |
| **事件与持股** | `8k`, `8k-exhibits`, `form4`, `form4-summary`, `13d` / `13g`, `13f`, `13f-aggregate`, `13f-diff`, `13f-summary`, `resolve` |
| **发现与专项披露** | `daily`, `efts`, `search`, `section`, `docs`, `doc`, `proxy`, `prospectus`, `foreign`, `fund` |
| **系统与诊断** | `doctor`, `cache`, `config`, `mcp setup`, `completions`, `serve` |

完整参数说明与用法示例见 [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md)。

## 安全与可靠性

- **默认只读**：仅访问公开的 SEC EDGAR 接口，不发交易请求、不存券商凭据。
- **内存与权限加固**：全局 `unsafe_code = "deny"`，MCP/HTTP 使用 `panic = "unwind"` 做单任务隔离；Unix 下配置、缓存目录为 `0o700`，文件及 `sec mcp setup` 写入的配置为 `0o600`。
- **MCP 健壮性**：异步非阻塞 stdio、有界并发、`ping`、工具级 `isError: true`、UTF-8 安全 `max_reply_bytes` 截断和回环 `Host` 头校验。
- **防 Prompt Injection**：原始财报文本严格作为不可信数据处理，详见 [`SECURITY.md`](SECURITY.md) 与 [`deny.toml`](deny.toml)。

## 可复现基准测试

本项目不编造跑分数据。使用自己的 SEC 身份标识在本地运行：

```bash
cargo build --release --locked
python3 scripts/bench_compare.py --ticker NVDA --runs 3 --include-edgartools
```

该脚本实测冷启动/热缓存耗时、输出字节数与峰值 RSS（如本地安装了 Python `edgartools`，可一并对比）。

## 文档与协议

- [`docs/USAGE.md`](docs/USAGE.md) — 实战使用指南（含真实验证案例与排查）
- [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md) — 完整 CLI 命令与参数参考
- [`skills/sec/SKILL.md`](skills/sec/SKILL.md) — Agent 工具选择与引用规范 Skill
- [`SECURITY.md`](SECURITY.md) — 威胁模型、权限与漏洞反馈说明
- [`docs/ROADMAP.md`](docs/ROADMAP.md) — 已完成里程碑与路线图
- [`deny.toml`](deny.toml) — 依赖漏洞、来源与许可证策略

基于 [MIT License](LICENSE) 开源。
