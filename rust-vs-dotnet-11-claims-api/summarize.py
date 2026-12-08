"""Turns results/raw/* into results/summary.md (medians across runs)."""
import csv
import glob
import json
import os
import re
import statistics

RAW = "results/raw"
VARIANTS = ["dotnet-jit", "dotnet-aot", "rust", "rust-mimalloc"]
ENDPOINTS = ["validate", "claims"]


def read_num(path):
    with open(path) as f:
        return int(f.read().strip())


def runs_of(variant):
    pattern = re.compile(rf"{re.escape(variant)}-(\d+)-startup-ms\.txt$")
    names = (os.path.basename(f) for f in glob.glob(f"{RAW}/*-startup-ms.txt"))
    return sorted(int(m.group(1)) for m in map(pattern.match, names) if m)


def med(values):
    values = [v for v in values if v is not None]
    return statistics.median(values) if values else None


def oha(path):
    with open(path) as f:
        d = json.load(f)
    p = d["latencyPercentiles"]
    codes = d.get("statusCodeDistribution", {})
    ok = sum(n for c, n in codes.items() if c.startswith("2"))
    return {
        "rps": d["summary"]["requestsPerSec"],
        "p50": p["p50"] * 1000,
        "p99": p["p99"] * 1000,
        "p999": p["p99.9"] * 1000,
        "non2xx": sum(codes.values()) - ok,
        # in-flight requests oha cancels when the -z window ends are not failures
        "errors": sum(n for e, n in d.get("errorDistribution", {}).items() if e != "aborted due to deadline"),
    }


def cpu(path, name):
    if not os.path.exists(path):
        return None
    with open(path) as f:
        for row in csv.reader(f):
            if row and row[0] == name:
                return float(row[1].rstrip("%"))
    return None


def mib(n):
    return n / 1024 / 1024


rows = []
for v in VARIANTS:
    runs = runs_of(v)
    if not runs:
        continue
    r = {"variant": v, "runs": len(runs)}
    r["startup_ms"] = med([read_num(f"{RAW}/{v}-{n}-startup-ms.txt") for n in runs])
    r["mem_idle_mib"] = mib(med([read_num(f"{RAW}/{v}-{n}-mem-idle.txt") for n in runs]))
    r["mem_peak_mib"] = mib(med([read_num(f"{RAW}/{v}-{n}-mem-peak.txt") for n in runs]))
    r["image_mib"] = mib(read_num(f"{RAW}/{v}-image-bytes.txt"))
    for ep in ENDPOINTS:
        mx = [oha(f"{RAW}/{v}-{n}-{ep}-max.json") for n in runs]
        rt = [oha(f"{RAW}/{v}-{n}-{ep}-rate.json") for n in runs]
        r[f"{ep}_max_rps"] = med([x["rps"] for x in mx])
        r[f"{ep}_max_p99"] = med([x["p99"] for x in mx])
        r[f"{ep}_rate_rps"] = med([x["rps"] for x in rt])
        r[f"{ep}_rate_p50"] = med([x["p50"] for x in rt])
        r[f"{ep}_rate_p99"] = med([x["p99"] for x in rt])
        r[f"{ep}_rate_p999"] = med([x["p999"] for x in rt])
        r[f"{ep}_failures"] = sum(x["non2xx"] + x["errors"] for x in mx + rt)
        r[f"{ep}_app_cpu"] = med([cpu(f"{RAW}/{v}-{n}-{ep}-stats.csv", "app") for n in runs])
        r[f"{ep}_db_cpu"] = med([cpu(f"{RAW}/{v}-{n}-{ep}-stats.csv", "db") for n in runs])
        r[f"{ep}_max_rps_all"] = [round(x["rps"]) for x in mx]
    rows.append(r)

with open("results/summary.json", "w") as f:
    json.dump(rows, f, indent=2)


def fmt(x, digits=1):
    return "n/a" if x is None else f"{x:,.{digits}f}"


lines = ["# Results (median of runs)", ""]
lines += ["| | " + " | ".join(r["variant"] for r in rows) + " |", "|---" * (len(rows) + 1) + "|"]


def line(label, key, digits=1):
    lines.append(f"| {label} | " + " | ".join(fmt(r.get(key), digits) for r in rows) + " |")


line("runs", "runs", 0)
line("startup to first 200 (ms)", "startup_ms", 0)
line("image size (MiB)", "image_mib")
line("memory idle (MiB)", "mem_idle_mib")
line("memory peak (MiB)", "mem_peak_mib")
for ep in ENDPOINTS:
    line(f"{ep}: max throughput (req/s)", f"{ep}_max_rps", 0)
    line(f"{ep}: p99 at max (ms)", f"{ep}_max_p99", 2)
    line(f"{ep}: fixed-rate achieved (req/s)", f"{ep}_rate_rps", 0)
    line(f"{ep}: fixed-rate p50 (ms)", f"{ep}_rate_p50", 2)
    line(f"{ep}: fixed-rate p99 (ms)", f"{ep}_rate_p99", 2)
    line(f"{ep}: fixed-rate p99.9 (ms)", f"{ep}_rate_p999", 2)
    line(f"{ep}: app CPU % (max phase)", f"{ep}_app_cpu", 0)
    line(f"{ep}: db CPU % (max phase)", f"{ep}_db_cpu", 0)
    line(f"{ep}: failed requests", f"{ep}_failures", 0)
lines += ["", "Max throughput per run:", ""]
for r in rows:
    lines.append(f"- {r['variant']}: " + ", ".join(f"{ep} {r[f'{ep}_max_rps_all']}" for ep in ENDPOINTS))

with open("results/summary.md", "w") as f:
    f.write("\n".join(lines) + "\n")
print("\n".join(lines))
