# Rust vs .NET 11: insurance claim intake API

One ordinary service written three ways, measured under the same container limits.

**The use case.** `POST /claims` receives a JSON insurance claim (~6.7 KB, 50 line items), validates
it (policy number format, email, dates, enums, per-item ranges, total limit), computes the total
and inserts one row into Postgres (`jsonb` for the items), returning `201` with the new id.
`POST /claims/validate` does the same work without the database, as a control: it shows the
language and runtime cost with the database taken out.

| Variant | Stack |
| --- | --- |
| `dotnet-jit` | .NET 11 minimal API (`CreateSlimBuilder`), System.Text.Json source generator, Npgsql, JIT |
| `dotnet-aot` | Same source, published with Native AOT |
| `rust` | axum + tokio + serde + sqlx, `cargo build --release` with the default profile |
| `rust-mimalloc` | Same Rust source with [mimalloc](https://github.com/purpleprotocol/mimalloc_rust) as the global allocator (`--features mimalloc`) |

The validation logic is the same algorithm in both languages, written the ordinary way for each:
no `unsafe`, no hand-rolled JSON. The only tuning is the opt-in `rust-mimalloc` variant, added
because swapping the allocator is a common first step for Rust services. Both sides use a 32-connection pool and
prepared statements (sqlx prepares by default; Npgsql gets `Max Auto Prepare=10`). Both return
identical response bodies for valid and invalid input (checked by `run.sh`, saved under
`results/raw/*-smoke-*.json`).

## Versions

| Component | Version |
| --- | --- |
| .NET SDK / runtime | 11.0.100 / 11.0.0 |
| Npgsql | 11.0.0 |
| Rust | 1.100.1 |
| axum / tokio / sqlx / serde_json | 0.8.9 / 1.54.1 / 0.9.1 / 1.0.157 (see `rust/Cargo.lock`) |
| mimalloc (crate) | 0.1.52 |
| PostgreSQL | 18.7 |
| Load generator | [oha](https://github.com/hatoo/oha) 1.17.0 |

## Setup

- Everything runs in Docker on one machine: AMD Ryzen 9 9950X3D, Windows 11, Docker Desktop 29.9
  (WSL2, kernel 5.15, cgroup v1), 8 vCPUs given to the Docker VM.
- CPUs are pinned so nothing competes: app on CPUs 0-1 with 512 MB memory (a small pod), Postgres
  on CPUs 2-4, load generator on CPUs 5-7.
- Each run starts a fresh database and a fresh app container.
- Per endpoint: 10 s warm-up, 30 s at 64 concurrent connections (max throughput), then 30 s at a
  fixed 2,000 req/s with `--latency-correction` (latency without coordinated omission).
- Startup: from container start to the first `200` on `/health`, polled from inside the app's
  network namespace, both timestamps from the same clock.
- Memory: container cgroup usage after startup (idle) and its peak after all load.
- Three runs per variant; `summarize.py` reports medians.

## Run it

```bash
docker build -t bench-pg db
docker build -t bench-dotnet-jit -f dotnet/Dockerfile dotnet
docker build -t bench-dotnet-aot -f dotnet/Dockerfile.aot dotnet
docker build -t bench-rust rust
docker build -t bench-rust-mimalloc --build-arg FEATURES=mimalloc rust
RATE=2000 ./run.sh 3          # ~35 minutes; results in results/summary.md
```

`run.sh` takes its CPU pinning, duration, connections and rate from environment variables; read the
top of the file. On a machine with more cores, give Postgres and the load generator more CPUs.

## Caveats

- One machine: the load generator, database and app share the host, even though their CPUs are
  separated.
- Docker Desktop on Windows runs containers in a WSL2 VM; absolute numbers will differ on bare
  Linux. The comparison between variants is the point, not the absolute numbers.
- Memory is cgroup usage, which includes page cache, not only the process heap.

## Results

See [`results/summary.md`](results/summary.md). Raw oha JSON and samples are in `results/raw/`.
