#!/usr/bin/env python3
"""Reproducible benchmark harness for sec-cli (and optional edgartools comparison).

Measures wall-clock latency and peak RSS without fabricating numbers.
Requires network access and SEC_IDENTITY (or EDGAR_IDENTITY) for live EDGAR queries.
"""

from __future__ import annotations

import argparse
import json
import os
import resource
import shutil
import statistics
import subprocess
import tempfile
import time
from typing import Any


def run_cmd(cmd: list[str], env: dict[str, str]) -> dict[str, Any]:
    start = time.perf_counter()
    before_rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    proc = subprocess.run(cmd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    elapsed_ms = (time.perf_counter() - start) * 1000.0
    after_rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    # macOS reports ru_maxrss in bytes; Linux reports kilobytes.
    divisor = 1024 * 1024 if os.uname().sysname == "Darwin" else 1024
    return {
        "cmd": " ".join(cmd),
        "returncode": proc.returncode,
        "elapsed_ms": round(elapsed_ms, 2),
        "stdout_bytes": len(proc.stdout.encode("utf-8")),
        "child_peak_rss_mb": round(max(before_rss, after_rss) / divisor, 2),
        "stderr": proc.stderr.strip()[:200] if proc.returncode != 0 else "",
    }


def bench_sec_cli(sec_bin: str, ticker: str, runs: int, identity: str) -> dict[str, Any]:
    cache_dir = tempfile.mkdtemp(prefix="sec-cli-bench-")
    env = os.environ.copy()
    env["SEC_IDENTITY"] = identity
    try:
        cold = run_cmd(
            [sec_bin, "--cache-dir", cache_dir, "metrics", "--ticker", ticker, "--latest", "2"],
            env,
        )
        warm_runs = [
            run_cmd(
                [sec_bin, "--cache-dir", cache_dir, "metrics", "--ticker", ticker, "--latest", "2"],
                env,
            )
            for _ in range(runs)
        ]
        warm_times = [r["elapsed_ms"] for r in warm_runs if r["returncode"] == 0]
        return {
            "tool": "sec-cli",
            "ticker": ticker,
            "cold": cold,
            "warm_median_ms": round(statistics.median(warm_times), 2) if warm_times else None,
            "warm_runs": warm_runs,
        }
    finally:
        shutil.rmtree(cache_dir, ignore_errors=True)


def bench_edgartools(ticker: str, runs: int, identity: str) -> dict[str, Any]:
    py = shutil.which("python3")
    if not py:
        return {"tool": "edgartools", "skipped": "python3 not found"}
    check = subprocess.run([py, "-c", "import edgar"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if check.returncode != 0:
        return {"tool": "edgartools", "skipped": "python package 'edgartools' not installed"}

    snippet = (
        f"import os; from edgar import Company, set_identity; "
        f"set_identity({identity!r}); c = Company({ticker!r}); "
        f"print(len(c.get_filings(form='10-K').latest(2)))"
    )
    env = os.environ.copy()
    cold = run_cmd([py, "-c", snippet], env)
    warm_runs = [run_cmd([py, "-c", snippet], env) for _ in range(runs)]
    warm_times = [r["elapsed_ms"] for r in warm_runs if r["returncode"] == 0]
    return {
        "tool": "edgartools",
        "ticker": ticker,
        "cold": cold,
        "warm_median_ms": round(statistics.median(warm_times), 2) if warm_times else None,
        "warm_runs": warm_runs,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Benchmark sec-cli cold/warm latency and RSS.")
    parser.add_argument("--sec-bin", default="./target/release/sec")
    parser.add_argument("--ticker", default="NVDA")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--identity", default=os.environ.get("SEC_IDENTITY") or os.environ.get("EDGAR_IDENTITY"))
    parser.add_argument("--include-edgartools", action="store_true")
    args = parser.parse_args()

    if not args.identity:
        parser.error("Provide --identity or set SEC_IDENTITY/EDGAR_IDENTITY")

    results: dict[str, Any] = {
        "sec_cli": bench_sec_cli(args.sec_bin, args.ticker, args.runs, args.identity),
    }
    if args.include_edgartools:
        results["edgartools"] = bench_edgartools(args.ticker, args.runs, args.identity)

    print(json.dumps(results, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
