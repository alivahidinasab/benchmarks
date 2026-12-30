# Rust vs .NET 11: insurance claim intake API, second version

The same service as in [`rust-vs-dotnet-11-claims-api`](../rust-vs-dotnet-11-claims-api), measured again,
because the first comparison was not fair to Rust.

**Short answer**

- **Written the way the documentation shows it, C# is faster:** 1.6 times the requests per second
  without the database, 1.2 times with it (Npgsql has prepared statements switched on, which sqlx does by default).
- **Tuned on both sides, Rust is faster:** 1.25 times without the database, 1.08 times with it.
- Tuning gave Rust 2.1 times its default throughput without the database, and C# 5% more.
- Rust starts in 50 ms, C# in about 340 ms (71 ms as Native AOT), and Rust needs much less memory: a sixth in the default
  variants, a bit more than a quarter in the tuned ones.
- With the database in the request, the median answer takes 2.2 ms in every variant.

## What was wrong with the first version

The first version measured what you get when you follow each stack's documentation, and then read the result
as "C# against Rust". The library source shows two things that only the Rust side paid for:

1. **JSON.** axum's `Json` extractor [parses through `serde_path_to_error`](https://github.com/tokio-rs/axum/blob/axum-v0.8.9/axum/src/json.rs#L194), which tracks the path of every field
   to give better error messages. With 50 items per claim that is a lot of tracking.
   axum's main branch already parses without it first and only tracks after an error; at the time of the
   measurement that was not released.
2. **Database.** sqlx pings a connection when it leaves the pool ([`test_before_acquire`](https://docs.rs/sqlx/0.9.1/sqlx/pool/struct.PoolOptions.html#method.test_before_acquire),
   on by default) and [again when it goes back](https://github.com/launchbadge/sqlx/blob/v0.9.1/sqlx-core/src/pool/connection.rs). That is two extra round trips for one insert.

A smaller difference: Kestrel sets TCP_NODELAY by default, axum 0.8 does not (its main branch does).

The order was also a problem: all C# runs came first and all Rust runs last, so a slow drift of the
machine would hit one language only.

## What is different here

Each language is measured at two levels, and `run.sh` measures every variant once per round, in rotating order.

| Variant | What it is |
| --- | --- |
| `dotnet-default` | Minimal API, System.Text.Json source generator, Npgsql, JIT |
| `rust-default` | axum with the `Json` extractor, sqlx with its default pool, `cargo build --release` |
| `dotnet-tuned` | Same code. Workstation instead of server garbage collector, `No Reset On Close=true` for Npgsql |
| `rust-tuned` | mimalloc, `serde_json::from_slice`, tokio-postgres with deadpool, TCP_NODELAY, fat LTO, one codegen unit, `x86-64-v3` |
| `dotnet-aot-tuned` | The C# code as Native AOT, optimised for speed, `x86-64-v3`, with the tuned settings |

No variant uses `unsafe` or hand-written JSON. All have a pool of 32 connections and prepared statements.

Three small changes to the C# code apply to all C# variants, the default one included: text limits count code points,
as in Rust (version 1 counted UTF-16 units, so the two disagreed on long texts with emoji), the line items go to the
database as UTF-8 bytes instead of a string, and extra connection settings come from an environment variable.

**Is it the same work?** `check.sh` sends valid and invalid claims to every variant and compares status, body and
the stored rows: all identical for these five requests. One known difference is not in the check: for valid JSON with a
wrong type, `rust-default` answers 422 and `rust-tuned` 400, and the tuned error text no longer names the field. It also counts the network packets that one insert sends to the database:

| | `dotnet-default` | `rust-default` | `dotnet-tuned` | `rust-tuned` | `dotnet-aot-tuned` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Packets per insert | 2.0 | 3.0 | 1.0 | 1.0 | 1.0 |

## Results

Medians of five rounds. No request failed. Everything is in [`results/summary.md`](results/summary.md).

| | `dotnet-default` | `rust-default` | `dotnet-tuned` | `rust-tuned` | `dotnet-aot-tuned` |
| --- | ---: | ---: | ---: | ---: | ---: |
| Validate only, max (req/s) | 63,008 | 39,142 | 66,079 | **82,810** | 51,230 |
| Validate and insert, max (req/s) | 9,907 | 8,331 | 11,127 | **12,018** | 10,503 |
| Validate only, p99 at 2,000 req/s (ms) | 0.93 | 0.37 | 0.38 | 0.31 | 0.41 |
| Validate and insert, p50 at 2,000 req/s (ms) | 2.20 | 2.19 | 2.18 | 2.18 | 2.19 |
| Startup (ms) | 341 | 51 | 342 | 50 | 71 |
| Peak memory (MiB) | 77.9 | 12.5 | 95.1 | 26.4 | 68.3 |
| Image (MiB) | 374.5 | 117.4 | 374.5 | 115.2 | 243.8 |

**Where Rust's speed comes from** (validate only, three rounds, [`results/steps/summary.md`](results/steps/summary.md)):

| Step | req/s | Gain |
| --- | ---: | ---: |
| `rust-default` | 35,779 | |
| Tuned code: `from_slice` instead of the `Json` extractor, TCP_NODELAY | 52,143 | +46% |
| plus mimalloc | 59,584 | +14% |
| plus LTO, one codegen unit, `x86-64-v3` | 74,470 | +25% |

### Every round, and a disturbance

At 12:24 another heavy program was started on the PC and kept running. Round 3 of `rust-default`, rounds 4 and 5
and the whole steps table were measured next to it and are about 4 to 16% slower without the database. No round was
removed. The last column is the median of the undisturbed rounds only.

| Validate only (req/s) | 1 | 2 | 3 | 4 | 5 | Undisturbed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `dotnet-default` | 63,008 | 64,459 | 64,536 | 55,173 | 56,208 | 64,459 |
| `rust-default` | 40,942 | 40,964 | 39,142 | 35,082 | 37,805 | 40,953 |
| `dotnet-tuned` | 66,079 | 66,144 | 67,696 | 55,578 | 56,526 | 66,144 |
| `rust-tuned` | 83,442 | 83,590 | 82,810 | 75,712 | 73,125 | 83,442 |
| `dotnet-aot-tuned` | 52,160 | 53,792 | 51,230 | 45,140 | 44,867 | 52,160 |

| Validate and insert (req/s) | 1 | 2 | 3 | 4 | 5 | Undisturbed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `dotnet-default` | 9,907 | 10,341 | 10,319 | 9,189 | 9,252 | 10,319 |
| `rust-default` | 8,541 | 8,535 | 7,804 | 8,331 | 8,185 | 8,538 |
| `dotnet-tuned` | 11,290 | 11,127 | 11,369 | 10,317 | 10,506 | 11,290 |
| `rust-tuned` | 12,094 | 12,018 | 12,065 | 10,122 | 11,458 | 12,065 |
| `dotnet-aot-tuned` | 10,503 | 10,727 | 10,625 | 9,865 | 10,071 | 10,625 |

Without the database the order of the five variants is the same in every round. With the database, `rust-tuned` beats
`dotnet-tuned` in four of five rounds, so read that 8% as a small lead.

### Processor time per claim

With the database, no variant reaches the limit of its two CPUs, so the maximum also depends on PostgreSQL and the
32 connections. CPU use at the maximum (one sample per round) divided by the requests per second gives, as the median:

| | `dotnet-default` | `rust-default` | `dotnet-tuned` | `rust-tuned` | `dotnet-aot-tuned` |
| --- | ---: | ---: | ---: | ---: | ---: |
| App CPU per inserted claim (µs) | 123 | 158 | 105 | 77 | 115 |

### The p99 with the database is not explained

At 2,000 req/s with the insert, the p99 of the tuned variants is worse than that of the default ones: a median of 26 ms
(`dotnet-tuned`) and 24 ms (`rust-tuned`) against 4 and 3 ms. `rust-tuned` was above 23 ms in every round. The other
variants jump between about 3 and 27 ms from one round to the next.

One suspect is PostgreSQL: faster variants write more rows just before this phase, and in an extra run (not part of the
published data) a checkpoint started in the middle of it. That is not proven. Do not use this number to compare the
languages, here or in the first version.

## Tried and not used

For C#: Npgsql/Kestrel inline scheduling (half the throughput), ReadyToRun (no gain), no adaptive heap size, a
non-concurrent collector and a bigger generation 0 (none better than the workstation collector alone).
These were short single runs, not part of the results.

Not tested: profile-guided optimisation for Rust and Native AOT (the .NET JIT does it by default while running), HTTP/2,
bare Linux, other frameworks.

## Versions

| Component | Version |
| --- | --- |
| .NET SDK / runtime | 11.0.100 / 11.0.1 |
| Npgsql | 11.0.0 |
| Rust | 1.101.0 |
| axum / tokio / serde_json | 0.8.9 / 1.55.1 / 1.0.157 |
| sqlx / tokio-postgres / deadpool-postgres | 0.9.1 / 0.7.19 / 0.14.2 |
| mimalloc (crate) | 0.1.52 |
| PostgreSQL | 18.7 |
| Load generator | [oha](https://github.com/hatoo/oha) 1.17.0 |

`rust/Cargo.lock` is the one from the measured images.

## Setup

- One machine: AMD Ryzen 9 9950X3D, Windows 11, Docker Desktop 4.102 (engine 29.10.1, WSL2), 8 vCPUs for the Docker VM.
- App on CPUs 0-1 with 512 MB, PostgreSQL on CPUs 2-4, load generator on CPUs 5-7. The load generator never used more
  than about 55% of its CPUs.
- Every measurement starts a fresh database and a fresh app container.
- Per endpoint: 15 s warm-up, 20 s at 64 connections for the maximum, 20 s at a fixed 2,000 req/s with
  `--latency-correction` for the latency.
- Startup: container start to the first `200` on `/health`. Memory: cgroup usage of the container, page cache included.

## Run it

Needs Docker, bash and Python 3.

```bash
./build.sh            # "./build.sh steps" also builds the two steps between default and tuned Rust
./check.sh            # same answers, same rows, packets per insert
./run.sh 5            # about 50 minutes; results in results/summary.md

# the steps table
VARIANTS="rust-default rust-step-1 rust-step-2 rust-tuned" ENDPOINTS=validate RAW=results/steps/raw ./run.sh 3
```

## Caveats

- The tuning is not symmetric. Rust got another way to parse, another database library, another allocator and other build
  settings. C# got two settings and no change in the code. Replacing the `ClaimItem` class by a struct, for example, was not tried.
- Every request is the same claim.
- One service on one machine, in a WSL2 VM. Absolute numbers will differ on bare Linux.
- Load generator, database and app share one processor, even though their CPUs are separated.
- "Tuned" means the changes an experienced developer would try first, not the limit of either language.
  If you find a better setting for either side, open an issue or a pull request.
