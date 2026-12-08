# Results (median of runs)

| | dotnet-jit | dotnet-aot | rust | rust-mimalloc |
|---|---|---|---|---|
| runs | 3 | 3 | 3 | 3 |
| startup to first 200 (ms) | 292 | 75 | 42 | 43 |
| image size (MiB) | 374.2 | 242.1 | 117.4 | 117.6 |
| memory idle (MiB) | 23.4 | 14.9 | 1.3 | 7.3 |
| memory peak (MiB) | 81.7 | 54.1 | 11.8 | 28.0 |
| validate: max throughput (req/s) | 66,829 | 53,856 | 42,585 | 44,909 |
| validate: p99 at max (ms) | 2.03 | 3.33 | 2.77 | 2.46 |
| validate: fixed-rate achieved (req/s) | 2,000 | 2,000 | 2,000 | 2,000 |
| validate: fixed-rate p50 (ms) | 0.23 | 0.24 | 0.20 | 0.20 |
| validate: fixed-rate p99 (ms) | 0.73 | 1.04 | 0.46 | 0.33 |
| validate: fixed-rate p99.9 (ms) | 1.35 | 7.70 | 3.10 | 0.52 |
| validate: app CPU % (max phase) | 201 | 198 | 206 | 211 |
| validate: db CPU % (max phase) | 0 | 0 | 0 | 0 |
| validate: failed requests | 0 | 0 | 0 | 0 |
| claims: max throughput (req/s) | 10,469 | 8,755 | 7,873 | 9,212 |
| claims: p99 at max (ms) | 10.76 | 18.43 | 15.93 | 10.91 |
| claims: fixed-rate achieved (req/s) | 2,000 | 2,000 | 2,000 | 2,000 |
| claims: fixed-rate p50 (ms) | 2.13 | 2.13 | 2.12 | 2.12 |
| claims: fixed-rate p99 (ms) | 3.48 | 10.00 | 7.73 | 3.85 |
| claims: fixed-rate p99.9 (ms) | 14.13 | 22.21 | 22.50 | 19.51 |
| claims: app CPU % (max phase) | 124 | 128 | 117 | 127 |
| claims: db CPU % (max phase) | 232 | 240 | 183 | 225 |
| claims: failed requests | 0 | 0 | 0 | 0 |

Max throughput per run:

- dotnet-jit: validate [65930, 66829, 67153], claims [9991, 10496, 10469]
- dotnet-aot: validate [51483, 54992, 53856], claims [8700, 9789, 8755]
- rust: validate [43876, 42585, 40931], claims [6395, 8742, 7873]
- rust-mimalloc: validate [44909, 44840, 46361], claims [9275, 9181, 9212]
