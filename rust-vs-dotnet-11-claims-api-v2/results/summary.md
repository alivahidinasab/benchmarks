# Results (median of all rounds)

| | dotnet-default | rust-default | dotnet-tuned | rust-tuned | dotnet-aot-tuned |
| --- | ---: | ---: | ---: | ---: | ---: |
| rounds | 5 | 5 | 5 | 5 | 5 |
| startup (ms) | 341 | 51 | 342 | 50 | 71 |
| memory after startup (MiB) | 21.4 | 1.3 | 21.1 | 7.2 | 15.9 |
| peak memory (MiB) | 77.9 | 12.5 | 95.1 | 26.4 | 68.3 |
| image (MiB) | 374.5 | 117.4 | 374.5 | 115.2 | 243.8 |
| validate only: max throughput (req/s) | 63,008 | 39,142 | 66,079 | 82,810 | 51,230 |
| validate only: lowest and highest round | 55,173 - 64,536 | 35,082 - 40,964 | 55,578 - 67,696 | 73,125 - 83,590 | 44,867 - 53,792 |
| validate only: p50 at a fixed rate (ms) | 0.24 | 0.23 | 0.24 | 0.20 | 0.26 |
| validate only: p99 at a fixed rate (ms) | 0.93 | 0.37 | 0.38 | 0.31 | 0.41 |
| validate only: p99.9 at a fixed rate (ms) | 1.55 | 0.47 | 1.29 | 0.40 | 0.91 |
| validate only: app CPU at max (%) | 196 | 200 | 191 | 197 | 198 |
| validate only: db CPU at max (%) | 0 | 0 | 0 | 0 | 0 |
| validate only: load CPU at max (%) | 106 | 120 | 112 | 156 | 89 |
| validate only: failed requests | 0 | 0 | 0 | 0 | 0 |
| validate and insert: max throughput (req/s) | 9,907 | 8,331 | 11,127 | 12,018 | 10,503 |
| validate and insert: lowest and highest round | 9,189 - 10,341 | 7,804 - 8,541 | 10,317 - 11,369 | 10,122 - 12,094 | 9,865 - 10,727 |
| validate and insert: p50 at a fixed rate (ms) | 2.20 | 2.19 | 2.18 | 2.18 | 2.19 |
| validate and insert: p99 at a fixed rate (ms) | 4.21 | 3.36 | 25.96 | 24.35 | 19.66 |
| validate and insert: p99.9 at a fixed rate (ms) | 20.98 | 20.17 | 90.27 | 78.95 | 26.55 |
| validate and insert: app CPU at max (%) | 124 | 135 | 117 | 91 | 121 |
| validate and insert: db CPU at max (%) | 231 | 196 | 199 | 217 | 204 |
| validate and insert: load CPU at max (%) | 40 | 32 | 46 | 41 | 42 |
| validate and insert: failed requests | 0 | 0 | 0 | 0 | 0 |
