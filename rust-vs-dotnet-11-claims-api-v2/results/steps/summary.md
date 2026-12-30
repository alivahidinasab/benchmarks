# Results (median of all rounds)

| | rust-default | rust-step-1 | rust-step-2 | rust-tuned |
| --- | ---: | ---: | ---: | ---: |
| rounds | 3 | 3 | 3 | 3 |
| startup (ms) | 54 | 55 | 57 | 49 |
| memory after startup (MiB) | 1.4 | 1.3 | 7.2 | 7.3 |
| peak memory (MiB) | 7.6 | 9.4 | 12.3 | 12.7 |
| image (MiB) | 117.4 | 116.2 | 116.5 | 115.2 |
| validate only: max throughput (req/s) | 35,779 | 52,143 | 59,584 | 74,470 |
| validate only: lowest and highest round | 35,242 - 37,305 | 51,909 - 54,802 | 57,847 - 60,118 | 74,219 - 75,124 |
| validate only: p50 at a fixed rate (ms) | 0.23 | 0.22 | 0.21 | 0.20 |
| validate only: p99 at a fixed rate (ms) | 0.36 | 0.34 | 0.32 | 0.31 |
| validate only: p99.9 at a fixed rate (ms) | 0.46 | 0.43 | 0.42 | 0.44 |
| validate only: app CPU at max (%) | 201 | 199 | 200 | 198 |
| validate only: db CPU at max (%) | 0 | 0 | 0 | 0 |
| validate only: load CPU at max (%) | 119 | 138 | 142 | 155 |
| validate only: failed requests | 0 | 0 | 0 | 0 |
