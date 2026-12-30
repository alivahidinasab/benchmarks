"""Turns results/raw/* into results/summary.md and summary.json: the median over all rounds, and the range for throughput."""
import csv
import json
import os
import re
import statistics
import sys

RAW = sys.argv[1] if len(sys.argv) > 1 else "results/raw"
OUT = os.path.dirname(RAW.rstrip("/"))
ORDER = ["dotnet-default", "rust-default", "rust-step-1", "rust-step-2", "dotnet-tuned", "rust-tuned", "dotnet-aot-tuned"]


def number(path):
    with open(path) as f:
        return int(f.read())


def oha(path):
    with open(path) as f:
        d = json.load(f)
    p, codes = d["latencyPercentiles"], d.get("statusCodeDistribution", {})
    ok = sum(n for c, n in codes.items() if c.startswith("2"))
    # requests still in flight when the time is up are not failures
    errors = sum(n for e, n in d.get("errorDistribution", {}).items() if e != "aborted due to deadline")
    return {"rps": d["summary"]["requestsPerSec"], "p50": p["p50"] * 1e3, "p99": p["p99"] * 1e3, "p99.9": p["p99.9"] * 1e3, "failed": sum(codes.values()) - ok + errors}


def cpu(path):
    with open(path) as f:
        return {row[0].rsplit("-", 1)[1]: float(row[1].rstrip("%")) for row in csv.reader(f) if row}


results = {}
for v in ORDER:
    rounds = sorted(int(m[1]) for m in (re.fullmatch(rf"{re.escape(v)}-(\d+)-mem-peak\.txt", x) for x in os.listdir(RAW)) if m)
    if not rounds:
        continue
    files = [f"{RAW}/{v}-{n}" for n in rounds]
    med = lambda values: statistics.median(values)
    r = {"rounds": len(rounds), "startup (ms)": med([number(f + "-startup-ms.txt") for f in files]),
         "memory after startup (MiB)": med([number(f + "-mem-idle.txt") for f in files]) / 2**20,
         "peak memory (MiB)": med([number(f + "-mem-peak.txt") for f in files]) / 2**20,
         "image (MiB)": number(f"{RAW}/{v}-image-bytes.txt") / 2**20}
    for ep, label in (("validate", "validate only"), ("claims", "validate and insert")):
        if not os.path.exists(f"{files[0]}-{ep}-max.json"):
            continue
        full, steady, load = [oha(f"{f}-{ep}-max.json") for f in files], [oha(f"{f}-{ep}-rate.json") for f in files], [cpu(f"{f}-{ep}-stats.csv") for f in files]
        r[f"{label}: max throughput (req/s)"] = med([x["rps"] for x in full])
        r[f"{label}: lowest and highest round"] = [min(x["rps"] for x in full), max(x["rps"] for x in full)]
        for p in ("p50", "p99", "p99.9"):
            r[f"{label}: {p} at a fixed rate (ms)"] = med([x[p] for x in steady])
        for part in ("app", "db", "load"):
            r[f"{label}: {part} CPU at max (%)"] = med([x[part] for x in load if part in x] or [0])
        r[f"{label}: failed requests"] = sum(x["failed"] for x in full + steady)
    results[v] = r


def show(key, x):
    if isinstance(x, list):
        return " - ".join(f"{n:,.0f}" for n in x)
    return f"{x:,.2f}" if "fixed rate" in key else f"{x:,.1f}" if "MiB" in key else f"{x:,.0f}"


keys = list(next(iter(results.values())))
lines = ["# Results (median of all rounds)", "", "| | " + " | ".join(results) + " |", "| --- |" + " ---: |" * len(results)]
lines += [f"| {k} | " + " | ".join(show(k, r[k]) for r in results.values()) + " |" for k in keys]
with open(f"{OUT}/summary.md", "w", newline="\n") as f:
    f.write("\n".join(lines) + "\n")
with open(f"{OUT}/summary.json", "w", newline="\n") as f:
    json.dump(results, f, indent=2)
print("\n".join(lines))
