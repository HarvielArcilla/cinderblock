# Raw results

Two runs of `run.sh`, one after the other, on 2026-12-30.

# Run 1

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 34 MB, 195146 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.14 us (0.50 us) | 0.44 us (1.13 us) | 2.54 us (29 us) | 4.99 us (78 us) | 172 us (1743 us) | 0.1 s | - |
| Differential dataflow, in process | 0.51 us (1.13 us) | 305 us (1342 us) | 1496 us (9117 us) | 950 us (4451 us) | 4657 us (27.1 ms) | 1.1 s | - |
| Cinderblock | 47 us (93 us) | 55 us (103 us) | 60 us (164 us) | 62 us (186 us) | 285 us (2416 us) | 1.3 s | 76 MB |
| Redis (script) | 52 us (110 us) | 120 us (273 us) | 314 us (2435 us) | 429 us (3859 us) | 4461 us (50.8 ms) | 8.2 s | 226 MB |
| FalkorDB | 166 us (323 us) | 6189 us (11.8 ms) | 22.9 ms (110.6 ms) | 19.5 ms (124.7 ms) | 69.2 ms (368.6 ms) | 12.8 s | 195 MB |
| PostgreSQL | 100 us (211 us) | 575 us (938 us) | 2166 us (13.0 ms) | 3029 us (18.5 ms) | 16.2 ms (140.4 ms) | 1.5 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 35 MB, 258087 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 138 us (1599 us) | 1.22 us (2.48 us) | 30 us (159 us) | 566 us (1641 us) | 0.2 s | - |
| Differential dataflow, in process | 6250 us (47.7 ms) | 411 us (999 us) | 2683 us (11.7 ms) | 23.6 ms (73.5 ms) | 1.2 s | - |
| Cinderblock | 666 us (5640 us) | 110 us (280 us) | 268 us (892 us) | 2614 us (6053 us) | 1.7 s | 77 MB |
| Redis (script) | 22.4 ms (227.8 ms) | 241 us (477 us) | 4606 us (23.9 ms) | 80.9 ms (225.8 ms) | 10.3 s | 295 MB |
| FalkorDB | 84.4 ms (467.5 ms) | 6868 us (10.5 ms) | 18.8 ms (50.9 ms) | 143.0 ms (471.0 ms) | 18.6 s | 259 MB |
| PostgreSQL | 68.6 ms (592.1 ms) | 706 us (1219 us) | 8534 us (41.1 ms) | 119.4 ms (284.3 ms) | 2.0 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 19 MB, 62051 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 48 us (1283 us) | 3.01 us (3.62 us) | 8.60 us (83 us) | 828 us (7660 us) | 0.1 s | - |
| Differential dataflow, in process | 5146 us (138.6 ms) | 330 us (992 us) | 2498 us (11.8 ms) | 78.3 ms (383.7 ms) | 1.0 s | - |
| Cinderblock | 348 us (10.7 ms) | 58 us (172 us) | 134 us (588 us) | 5148 us (33.3 ms) | 1.3 s | 46 MB |
| Redis (script) | 21.7 ms (825.7 ms) | 132 us (499 us) | 4758 us (32.0 ms) | 299.4 ms (2104.2 ms) | 8.2 s | 285 MB |
| FalkorDB | 58.0 ms (1291.5 ms) | 2969 us (9945 us) | 13.8 ms (84.1 ms) | 340.3 ms (2213.8 ms) | 18.4 s | 283 MB |
| PostgreSQL | 50.5 ms (1703.0 ms) | 636 us (2036 us) | 7181 us (56.0 ms) | 355.0 ms (2333.1 ms) | 1.6 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 5.2 s, 920 MB, 160 bytes per item.

| Removed | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 10.7 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 13.9 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 10.5 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 11.1 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 12.3 ms |
| package quote | 95 | 2759498 | 4002114 | 657.4 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 684.6 ms |
| package syn | 348 | 2740318 | 3975616 | 484.1 ms |
| package serde | 313 | 2362344 | 3392076 | 407.8 ms |
| package itoa | 38 | 2229420 | 3128696 | 383.6 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 603.2 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 317.7 ms |
| package thiserror | 98 | 2018542 | 2928110 | 348.8 ms |

985 of kind advisory: median 15.1 us, p99 20.2 ms, slowest 336.8 ms

177128 of kind package: median 2.2 us, p99 1.2 ms, slowest 850.9 ms

# Run 2

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 34 MB, 195146 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.14 us (0.49 us) | 0.46 us (1.27 us) | 2.59 us (28 us) | 4.96 us (73 us) | 174 us (1627 us) | 0.1 s | - |
| Differential dataflow, in process | 0.59 us (1.24 us) | 376 us (1560 us) | 1826 us (11.6 ms) | 1163 us (5638 us) | 5491 us (32.2 ms) | 1.1 s | - |
| Cinderblock | 48 us (109 us) | 57 us (123 us) | 63 us (222 us) | 65 us (209 us) | 336 us (2437 us) | 1.5 s | 76 MB |
| Redis (script) | 43 us (116 us) | 110 us (275 us) | 306 us (2419 us) | 433 us (3964 us) | 5133 us (48.5 ms) | 7.7 s | 224 MB |
| FalkorDB | 178 us (341 us) | 6427 us (13.7 ms) | 23.6 ms (114.5 ms) | 20.3 ms (134.3 ms) | 70.6 ms (345.6 ms) | 14.0 s | 207 MB |
| PostgreSQL | 102 us (208 us) | 602 us (1003 us) | 2259 us (13.8 ms) | 3136 us (19.9 ms) | 16.7 ms (151.3 ms) | 1.8 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 35 MB, 258087 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 148 us (1809 us) | 1.39 us (3.39 us) | 32 us (159 us) | 601 us (1688 us) | 0.2 s | - |
| Differential dataflow, in process | 9055 us (72.2 ms) | 660 us (1138 us) | 3914 us (15.9 ms) | 33.5 ms (72.1 ms) | 1.7 s | - |
| Cinderblock | 751 us (7673 us) | 104 us (255 us) | 300 us (1045 us) | 2856 us (6651 us) | 1.9 s | 77 MB |
| Redis (script) | 24.7 ms (272.0 ms) | 608 us (11.1 ms) | 5125 us (25.8 ms) | 90.4 ms (263.7 ms) | 11.6 s | 295 MB |
| FalkorDB | 91.5 ms (598.0 ms) | 7448 us (18.6 ms) | 20.5 ms (64.1 ms) | 151.2 ms (436.6 ms) | 18.9 s | 253 MB |
| PostgreSQL | 78.3 ms (752.7 ms) | 820 us (1441 us) | 9154 us (44.8 ms) | 133.6 ms (303.3 ms) | 2.2 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 19 MB, 62051 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 50 us (1481 us) | 2.69 us (4.66 us) | 8.25 us (91 us) | 884 us (7333 us) | 0.1 s | - |
| Differential dataflow, in process | 5969 us (148.2 ms) | 358 us (975 us) | 2860 us (16.7 ms) | 87.1 ms (365.4 ms) | 1.1 s | - |
| Cinderblock | 392 us (10.8 ms) | 68 us (245 us) | 163 us (662 us) | 5386 us (32.3 ms) | 1.5 s | 46 MB |
| Redis (script) | 22.7 ms (841.5 ms) | 156 us (894 us) | 5464 us (30.6 ms) | 333.9 ms (2330.9 ms) | 9.9 s | 293 MB |
| FalkorDB | 62.6 ms (1414.5 ms) | 3252 us (9966 us) | 14.7 ms (83.3 ms) | 379.4 ms (2687.8 ms) | 19.3 s | 294 MB |
| PostgreSQL | 51.3 ms (1753.3 ms) | 674 us (2255 us) | 7469 us (59.4 ms) | 361.8 ms (2149.2 ms) | 1.9 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 5.4 s, 920 MB, 160 bytes per item.

| Removed | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 10.7 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 14.7 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 10.8 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 11.3 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 11.2 ms |
| package quote | 95 | 2759498 | 4002114 | 730.2 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 678.4 ms |
| package syn | 348 | 2740318 | 3975616 | 452.6 ms |
| package serde | 313 | 2362344 | 3392076 | 464.0 ms |
| package itoa | 38 | 2229420 | 3128696 | 498.4 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 405.6 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 288.0 ms |
| package thiserror | 98 | 2018542 | 2928110 | 310.6 ms |

985 of kind advisory: median 15.0 us, p99 19.7 ms, slowest 326.9 ms

177128 of kind package: median 2.4 us, p99 1.4 ms, slowest 730.2 ms
