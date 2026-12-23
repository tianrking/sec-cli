# sec-cli

**为 AI Agent 打造的 SEC 财报与金融证据引擎。**
每一个数字都可追溯到原始 XBRL Fact、accession 编号和 SEC Filing URL。

[![Rust](https://img.shields.io/badge/Rust-2024-orange)](https://www.rust-lang.org/)
[![CI](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/ci.yml)
[![Release](https://github.com/tianrking/sec-cli/actions/workflows/release.yml/badge.svg)](https://github.com/tianrking/sec-cli/actions/workflows/release.yml)
[![SEC EDGAR](https://img.shields.io/badge/Data-SEC%20EDGAR-blue)](https://www.sec.gov/edgar)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![English](https://img.shields.io/badge/README-English-blue)](README.md)

`sec-cli` 是一个只读、极速的单文件 Rust 工具，用于查询 SEC EDGAR 财报、跨期对比 10-K/10-Q 文本与指标变化、横向对比多家同行公司、运行确定性 DCF 估值计算，并校验 AI 草稿中的财务数字是否与官方财报一致。支持 CLI、本地 HTTP API 和 MCP 三种接入方式。

## 为什么选择 `sec-cli`？

- **证据优先**：指标、比率、跨期 Diff 和核验结果全部附带 `accession`、`fact_id`（如有）和 `source_url`。
- **拒绝让 LLM 心算**：毛利率、ROIC、FCF、Piotroski F-Score、Altman Z'' / Beneish M-Score 近似值、DCF 与 3×3 敏感性矩阵均由 Rust 精确计算。
- **Agent 原生 MCP 服务**：异步非阻塞 stdio + 可选 HTTP Streamable MCP（`--listen`），支持 `ping`、`initialize.instructions`、工具级 `isError: true`、UTF-8 安全 `max_reply_bytes` 截断和 `panic = "unwind"` 任务级隔离。
- **只读与本地隐私默认**：不发交易请求、不存券商凭据、强制 `unsafe_code = "deny"`、Unix 下缓存/配置目录 `0o700` 且文件 `0o600`、HTTP 默认仅绑定回环地址。

## 30 秒快速上手

### 1. 安装

```bash
# 从源码构建安装（Rust 2024 edition）
cargo install --git https://github.com/tianrking/sec-cli

# 或从 Releases 下载预编译二进制
# https://github.com/tianrking/sec-cli/releases/latest
```

### 2. 配置 SEC EDGAR 身份标识

```bash
sec config set-identity "Your Name your.email@example.com"
```

### 3. 一键接入 AI Agent

```bash
# 预览将要修改的配置，不写入磁盘
sec mcp setup --print

# 自动探测并配置 Claude Code / Claude Desktop / Cursor / OpenCode / Antigravity
sec mcp setup
```

若目标配置中已存在不同的 `sec-cli` 条目，默认不会覆盖；仅在显式传入 `--force` 时才会创建 `.bak` 备份并更新。
配套 Agent Skill 位于 [`skills/sec/SKILL.md`](skills/sec/SKILL.md)。

## 核心工作流

```bash
# 1. 财报跨期 Diff（Risk Factors / MD&A 新增、删除、修改段落 + 指标与健康分变化）
sec diff --ticker NVDA --form 10-K --sections risk-factors,mda --pretty

# 2. 多公司横向对比（并发执行、单公司失败不影响整体、保留来源引用）
sec compare --tickers NVDA,AMD,AVGO --form 10-K --pretty

# 3. 确定性 DCF 估值（自动读取 SEC 观测值，输出 3x3 敏感性矩阵与 observed/assumed 来源标签）
sec dcf --ticker NVDA --shares 24500000000 --discount-rate 0.10 --terminal-growth 0.025 --pretty

# 4. 防幻觉数字核验（支持中英文自由文本或 JSON claims 与官方财报比对）
sec verify --ticker NVDA --text "毛利率 75.0%, FCF: $60.9B" --pretty

# 5. 一键研究包（并发拉取章节、按 10-K/10-Q 匹配口径、返回 status 与结构化 next_calls）
sec agent-pack --ticker AAPL --form 10-Q --sections risk-factors,mda --pretty
```

## 可以直接问 Agent 的问题

接入 `sec mcp setup` 后，可以直接在 Claude Code / Cursor / Antigravity 中提问：

- *“对比 NVIDIA 最新 10-K 和上一期，Risk Factors 新增/删除了哪些内容？毛利率和自由现金流变化如何？请附上 accession 和 source_url。”*
- *“横向对比 NVDA、AMD、AVGO 的营收增速、毛利率、营业利润率、ROIC 和 Piotroski F-Score。”*
- *“用 9% 和 10% 的 WACC 给 AAPL 跑一份确定性 DCF，明确区分来自 SEC 的观测值与模型假设值。”*
- *“核验这段财报总结里的所有财务数字是否与官方 SEC 财报一致。”*

## 可信度分层（Trust Model）

| 层级 | 含义 | 示例 |
| --- | --- | --- |
| **Observed（观测值）** | 直接来自 SEC EDGAR submissions / CompanyFacts XBRL | 营收、净利润、现金、总债务、10-K/10-Q 原文节选 |
| **Computed（计算值）** | 由 Rust 根据观测值确定的公式计算得出 | 毛利率/净利率、FCF、ROIC、Piotroski F-Score、DCF EV |
| **Assumed（假设值）** | 由用户传入或显式默认值的模型参数 | WACC（`discount_rate`）、`terminal_growth`、自定义 `growth_rate` |

## 架构与接口

- **CLI**：`sec <command>`，支持 `json`、`pretty`、`jsonl`、`csv`、`table` 输出及 Arrow IPC / Parquet 导出（`sec export`）。
- **Stdio MCP**：`sec mcp`（异步非阻塞、有界并发、`max_reply_bytes` 字节预算）。
- **HTTP Streamable MCP**：`sec mcp --listen 127.0.0.1:8717`（回环 `Host` 校验，仅允许精确 `--cors-origin`）。
- **本地 HTTP API**：`sec serve`（默认 `127.0.0.1:8716`，提供 `/v1/agent-pack`、`/v1/diff`、`/v1/compare`、`/v1/dcf`、`/v1/verify`）。

完整命令与参数文档见 [`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md)。

## 可复现基准测试

本项目不编造跑分数据。使用自己的 SEC 身份标识在本地运行：

```bash
cargo build --release --locked
python3 scripts/bench_compare.py --ticker NVDA --runs 3 --include-edgartools
```

该脚本会实测冷启动/热缓存耗时、输出字节数与峰值 RSS（如本地安装了 Python `edgartools`，可一并对比）。

## 安全与文档

- 安全边界、权限模型、回环默认值与防 Prompt Injection 说明：[`SECURITY.md`](SECURITY.md)
- 供应链依赖与许可证策略：[`deny.toml`](deny.toml)
- 完整 CLI 参考文档：[`docs/CLI_REFERENCE.md`](docs/CLI_REFERENCE.md)
- Agent Skill 说明：[`skills/sec/SKILL.md`](skills/sec/SKILL.md)
- 路线图：[`docs/ROADMAP.md`](docs/ROADMAP.md)

## License

MIT — 详见 [`LICENSE`](LICENSE)。
