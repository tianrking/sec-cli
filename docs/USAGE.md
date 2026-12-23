# sec-cli 实战使用指南 / Practical Usage Guide

> 一句话原则：**让 Rust 做解析、对比与计算，让 AI Agent 做推理与总结，每一个数字都必须带 `accession` 和 `source_url`。**

---

## 1. 初次配置（只需一次）

SEC EDGAR 要求所有请求携带可识别的 `User-Agent`（姓名 + 邮箱）：

```bash
# 保存到私有配置（Unix 下目录 0o700，文件 0o600）
sec config set-identity "Your Name your.email@example.com"

# 查看当前配置路径与内容
sec config path
sec config show
```

也可以通过环境变量临时覆盖：

```bash
export SEC_IDENTITY="Your Name your.email@example.com"
# 兼容 edgartools 环境变量名：
export EDGAR_IDENTITY="Your Name your.email@example.com"
```

---

## 2. 接入 AI Agent（MCP）

### 方式 A：自动配置（推荐）

支持自动探测并写入 **Claude Code**、**Claude Desktop**、**Cursor**、**OpenCode**、**Antigravity**：

```bash
# 1) 先预览，不改任何文件
sec mcp setup --print

# 2) 仅配置指定客户端
sec mcp setup --clients claude-code,cursor,antigravity

# 3) 自动配置本机已探测到的所有客户端
sec mcp setup
```

- 如果目标配置中已存在不同的 `sec-cli` 条目，默认会返回 `status: "conflict"` 并**拒绝覆盖**。
- 确认要覆盖时加上 `--force`，程序会先创建 `.json.bak` 备份再写入（文件权限限制为 `0o600`）。

### 方式 B：HTTP Streamable MCP（多 Agent 共享缓存）

```bash
# 默认仅建议绑定回环地址；启用 Host 头校验；--cors-origin 只接受精确来源，禁止 "*"
sec mcp --listen 127.0.0.1:8717 --max-reply-bytes 32768

# 健康检查
curl http://127.0.0.1:8717/health
```

### 配套 Skill

把 [`skills/sec/SKILL.md`](../skills/sec/SKILL.md) 放进 Agent 的 Skills 目录后，Agent 会自动遵循推荐工具顺序（`sec_agent_pack` → `sec_diff` / `sec_compare` / `sec_dcf` / `sec_verify` → 专项解析工具）、出处引用要求和截断自愈规则。

---

## 3. 五大核心实战场景

### 场景 1：多公司横向对比（`sec compare`）

适合投研初筛、财报季同业比较。内部并发拉取，单个 ticker 失败只影响该条目（整体标记 `status: "partial"`）：

```bash
sec compare --tickers NVDA,AMD,AVGO --form 10-K \
  --metrics revenue_growth,gross_margin,operating_margin,free_cash_flow,roic --pretty
```

真实实测摘要（来自 SEC EDGAR）：
- `NVDA` (`2026-01-25`): `revenue_growth 65.47%` | `gross_margin 71.07%` | `operating_margin 60.38%` | `free_cash_flow $96.68B` | `roic 71.33%` | `piotroski_f_score 4/9`
- `AMD` (`2025-12-27`): `revenue_growth 34.34%` | `gross_margin 49.52%` | `operating_margin 10.66%` | `free_cash_flow $6.74B` | `roic 6.09%` | `piotroski_f_score 8/9`
- `AVGO` (`2026-11-01`): `revenue_growth 66.75%` | `gross_margin 68.54%` | `operating_margin 51.39%` | `free_cash_flow $45.28B` | `roic 33.76%` | `piotroski_f_score 8/9`

> 小技巧：把 `--form 10-K` 改成 `--form 10-Q` 可切到季报口径。

### 场景 2：财报跨期 Diff（`sec diff`）

对比最新两份 `10-K` / `10-Q`（或用 `--current` / `--previous` 指定 accession），返回段落级新增/删除/修改（含 Jaccard 相似度）以及指标与健康分 delta：

```bash
sec diff --ticker NVDA --form 10-K --sections risk-factors,mda --pretty
```

如果某一份报告未匹配到某个章节，不会静默失败或崩掉，而是返回 `status: "partial"`、`warnings` 说明以及其余完整的 `metric_deltas`（例如 `NVDA` 实测返回 52 条指标变化 + 3 条健康分变化）和 `score_deltas`。

### 场景 3：确定性 DCF 估值（`sec dcf`）

杜绝 LLM 心算折现。自动从 SEC 观测值填入 `base_fcf`、`cash_and_equivalents`、`total_debt`，并把 `observed`（官方财报事实）与 `assumed`（模型假设）分开标注，附带 3×3 `discount_rate × terminal_growth` 敏感性矩阵：

```bash
# 使用 SEC 自动读取的 FCF / 现金 / 债务，手动传入稀释股本与假设参数
sec dcf --ticker NVDA \
  --shares 24500000000 \
  --discount-rate 0.10 \
  --terminal-growth 0.025 \
  --years 5 \
  --pretty

# 也可显式覆盖任意输入（被覆盖项会标为 assumed）
sec dcf --ticker NVDA --fcf 95000000000 --growth-rate 0.15 --discount-rate 0.095 --pretty
```

### 场景 4：防幻觉数字核验（`sec verify`）

在发出研报/摘要前，自动核验文本里的中英文财务指标是否与 SEC 官方数据一致（支持 `%`、`bps`、`B/M/K`、`x` 倍数，以及 JSON claims 数组）：

```bash
# 中英文自由文本直接校验
sec verify --ticker NVDA --text "毛利率 71.1%, FCF: \$96.7B, revenue growth 65.5%" --pretty

# 结构化 JSON 精确校验（容差默认 100 bps = 1%，可用 --tolerance-bps 收紧）
sec verify --ticker NVDA --tolerance-bps 50 \
  --claims-json '[{"metric":"gross_margin","value":0.7107},{"metric":"roic","value":0.7133}]' \
  --pretty
```

每条结果会明确标出：`verified` / `mismatch` / `not_found`，并附上 `observed_value`、`delta`、`accession`、`fact_id`、`source_url`。

### 场景 5：一键研究包（`sec agent-pack`）

并发拉取指定章节、按 `--form` 精确匹配 `10-K` / `10-Q` 指标和评分，并返回 `status`、`warnings`、`source_urls` 以及下一步建议的 MCP 调用 `next_calls`：

```bash
sec agent-pack --ticker AAPL --form 10-Q --sections risk-factors,mda --metrics-latest 4 --pretty
```

---

## 4. 高频专项命令速查

| 目标 | 命令 |
| --- | --- |
| 查某公司最新财报列表 | `sec filings --ticker AAPL --form 10-K --latest 5 --output table` |
| 查单项指标明细与出处 | `sec metrics --ticker NVDA --period annual --latest 2 --pretty` |
| 看 Piotroski / Altman / Beneish 拆解 | `sec scores --ticker NVDA --period annual --latest 1 --pretty` |
| 校验 XBRL 勾稽关系 | `sec xbrl-calc --ticker AAPL --form 10-K --latest 1 --pretty` |
| 13F 机构持仓变化（QoQ） | `sec 13f-diff --investor "Berkshire Hathaway" --pretty` |
| 内部人交易（Form 4） | `sec form4-summary --ticker NVDA --latest 5 --pretty` |
| 8-K 重大事件与财报附件 | `sec 8k-exhibits --ticker NVDA --latest 5 --pretty` |
| 全市场关键词搜索（EFTS） | `sec efts --query "export controls" --form 10-K --limit 10 --pretty` |
| 导出 Parquet 给 DuckDB/Polars | `sec export --kind metrics --ticker NVDA --format parquet --out nvda.parquet` |
| 本地 JSON HTTP API | `sec serve --host 127.0.0.1 --port 8716` |

全部命令参数见 [`docs/CLI_REFERENCE.md`](CLI_REFERENCE.md)。

---

## 5. 输出格式与 MCP 排查

- **输出模式**：所有命令支持 `--output json | pretty | jsonl | csv | table`。
- **MCP 截断（`truncated: true`）**：说明输出超过 `max_reply_bytes`（默认 `32768` 字节）。缩小 `latest` / `section_limit_bytes` / 过滤具体指标，或在参数里传入更大的 `max_reply_bytes`。
- **MCP 工具错误（`isError: true`）**：按返回文本修正参数（如 `ticker` 与 `cik` 不要同时传、确认 `form` 名称）后重试即可，不会杀死 MCP 进程。
- **限速与缓存**：内置 SEC 请求限速和本地 SHA-256 URL 缓存（`0o700`/`0o600`），可用 `--cache-dir` 指定自定义缓存目录。
- **遇到 `status: "partial"`**：部分非关键子任务（例如某份财报的 HTML 标题风格特殊导致某章节未提取到）失败或缺失，但已拿到的其他数据仍完整返回；检查 `warnings` 字段即可定位。
