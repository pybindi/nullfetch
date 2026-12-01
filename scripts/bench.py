#!/usr/bin/env python3
"""Startup benchmark for nullfetch using only the Python standard library."""

from __future__ import annotations

import argparse
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BIN = ROOT / "target" / "release" / "nullfetch"

CASES = {
    "default": ["--logo", "none", "--no-color"],
    "json-config": ["--logo", "none", "--no-color", "--format", "json"],
    "json-compact": ["--logo", "none", "--no-color", "--json=compact"],
    "minimal": ["--logo", "none", "--no-color", "--only", "os,kernel,cpu,ram"],
    "all-warm": ["--logo", "none", "--no-color", "--all", "--no-network"],
}


def measure(binary: Path, args: list[str], runs: int, warmup: int) -> tuple[float, float]:
    env = os.environ.copy()
    env["NO_COLOR"] = "1"
    samples: list[float] = []
    for _ in range(warmup):
        subprocess.run([str(binary), *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env)
    for _ in range(runs):
        start = time.perf_counter()
        subprocess.run([str(binary), *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env)
        samples.append((time.perf_counter() - start) * 1000.0)
    return statistics.median(samples), min(samples)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=DEFAULT_BIN)
    parser.add_argument("--runs", type=int, default=15)
    parser.add_argument("--warmup", type=int, default=3)
    parser.add_argument("--fastfetch", action="store_true", help="also measure fastfetch when available")
    ns = parser.parse_args()

    binary = ns.binary.expanduser().resolve()
    if not binary.is_file():
        parser.error(f"binary not found: {binary} (run cargo build --release first)")

    rows: list[tuple[str, float, float]] = []
    for name, args in CASES.items():
        rows.append((name, *measure(binary, args, ns.runs, ns.warmup)))

    if ns.fastfetch:
        fastfetch = shutil.which("fastfetch")
        if fastfetch:
            rows.append(("fastfetch", *measure(Path(fastfetch), ["--logo", "none"], ns.runs, ns.warmup)))

    print(f"{'case':<12} {'median':>10} {'min':>10}")
    for name, median, fastest in rows:
        print(f"{name:<12} {median:>8.2f} ms {fastest:>8.2f} ms")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
