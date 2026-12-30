# Raw results

Two runs of `run.sh`, one after the other, with version 0.2.0 on 2026-12-30.

# Run 1

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 44 MB, 195146 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.20 us (0.58 us) | 0.69 us (1.48 us) | 3.64 us (40 us) | 7.61 us (110 us) | 265 us (2683 us) | 0.2 s | - |
| Differential dataflow, in process | 0.58 us (1.28 us) | 425 us (1867 us) | 2047 us (12.2 ms) | 1325 us (6219 us) | 6148 us (43.9 ms) | 1.8 s | - |
| Cinderblock | 48 us (121 us) | 57 us (142 us) | 65 us (226 us) | 66 us (261 us) | 365 us (2713 us) | 1.4 s | 84 MB |
| Redis (script) | 49 us (126 us) | 121 us (294 us) | 328 us (2467 us) | 455 us (4312 us) | 4762 us (53.1 ms) | 8.4 s | 224 MB |
| FalkorDB | 173 us (315 us) | 6221 us (12.6 ms) | 22.8 ms (114.5 ms) | 19.6 ms (124.6 ms) | 68.3 ms (336.5 ms) | 13.4 s | 198 MB |
| PostgreSQL | 97 us (194 us) | 495 us (880 us) | 1930 us (12.0 ms) | 2948 us (17.8 ms) | 16.8 ms (134.8 ms) | 1.4 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 51 MB, 258087 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 155 us (1623 us) | 1.79 us (9.22 us) | 48 us (251 us) | 823 us (2354 us) | 0.2 s | - |
| Differential dataflow, in process | 5815 us (42.8 ms) | 409 us (709 us) | 2606 us (11.7 ms) | 21.6 ms (43.6 ms) | 1.1 s | - |
| Cinderblock | 696 us (6017 us) | 90 us (224 us) | 290 us (1069 us) | 2907 us (7322 us) | 1.7 s | 88 MB |
| Redis (script) | 23.2 ms (266.0 ms) | 269 us (989 us) | 4902 us (26.5 ms) | 82.0 ms (209.8 ms) | 11.3 s | 293 MB |
| FalkorDB | 80.2 ms (507.5 ms) | 7041 us (15.8 ms) | 17.7 ms (51.3 ms) | 134.9 ms (314.7 ms) | 18.3 s | 248 MB |
| PostgreSQL | 67.7 ms (589.9 ms) | 653 us (1084 us) | 8210 us (41.3 ms) | 118.1 ms (277.7 ms) | 2.2 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 46 MB, 62051 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 97 us (2771 us) | 7.24 us (9.50 us) | 23 us (161 us) | 1862 us (15.5 ms) | 0.1 s | - |
| Differential dataflow, in process | 5134 us (135.3 ms) | 331 us (1001 us) | 2477 us (12.1 ms) | 78.6 ms (389.7 ms) | 1.7 s | - |
| Cinderblock | 446 us (10.7 ms) | 67 us (260 us) | 175 us (782 us) | 6419 us (63.3 ms) | 1.5 s | 73 MB |
| Redis (script) | 22.7 ms (858.0 ms) | 143 us (524 us) | 4921 us (34.4 ms) | 307.5 ms (2332.4 ms) | 9.3 s | 295 MB |
| FalkorDB | 62.8 ms (1432.1 ms) | 3264 us (9763 us) | 14.9 ms (86.5 ms) | 385.3 ms (2221.0 ms) | 19.1 s | 331 MB |
| PostgreSQL | 60.1 ms (1815.0 ms) | 697 us (2067 us) | 7938 us (64.7 ms) | 418.9 ms (3284.3 ms) | 2.0 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 7.1 s, 1376 MB, 240 bytes per item.

Of this, history: 392 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 32.5 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 30.8 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 26.7 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 27.8 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 28.0 ms |
| package quote | 95 | 2759498 | 4002114 | 1171.9 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 1172.2 ms |
| package syn | 348 | 2740318 | 3975616 | 1134.8 ms |
| package serde | 313 | 2362344 | 3392076 | 1486.1 ms |
| package itoa | 38 | 2229420 | 3128696 | 789.4 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 944.0 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 790.1 ms |
| package thiserror | 98 | 2018542 | 2928110 | 792.6 ms |

985 of kind advisory: median 34.2 us, p99 101.6 ms, slowest 669.8 ms

177128 of kind package: median 4.9 us, p99 2.9 ms, slowest 1486.1 ms

Removing package quote for real: 4002114 void items in 679.1 ms

# Run 2

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 44 MB, 195146 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.21 us (0.60 us) | 0.71 us (1.64 us) | 4.06 us (49 us) | 7.95 us (117 us) | 292 us (3046 us) | 0.2 s | - |
| Differential dataflow, in process | 0.56 us (1.23 us) | 336 us (1485 us) | 1609 us (10.4 ms) | 1047 us (5102 us) | 5068 us (27.0 ms) | 1.2 s | - |
| Cinderblock | 47 us (90 us) | 56 us (103 us) | 62 us (195 us) | 63 us (205 us) | 353 us (3032 us) | 1.4 s | 84 MB |
| Redis (script) | 45 us (102 us) | 111 us (243 us) | 305 us (2471 us) | 426 us (3948 us) | 4787 us (52.5 ms) | 6.9 s | 227 MB |
| FalkorDB | 174 us (328 us) | 6243 us (12.8 ms) | 23.1 ms (112.1 ms) | 19.6 ms (125.5 ms) | 69.4 ms (309.7 ms) | 14.7 s | 187 MB |
| PostgreSQL | 99 us (205 us) | 584 us (1007 us) | 2214 us (12.6 ms) | 3048 us (19.2 ms) | 16.1 ms (148.3 ms) | 1.7 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 51 MB, 258087 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 163 us (2017 us) | 1.72 us (4.48 us) | 48 us (261 us) | 840 us (2393 us) | 0.2 s | - |
| Differential dataflow, in process | 6377 us (45.2 ms) | 441 us (1213 us) | 2838 us (12.2 ms) | 23.6 ms (44.5 ms) | 1.0 s | - |
| Cinderblock | 671 us (5889 us) | 83 us (240 us) | 273 us (927 us) | 2838 us (7233 us) | 1.6 s | 88 MB |
| Redis (script) | 22.1 ms (218.9 ms) | 229 us (419 us) | 4444 us (22.7 ms) | 79.5 ms (213.0 ms) | 10.5 s | 294 MB |
| FalkorDB | 80.6 ms (508.2 ms) | 6662 us (10.2 ms) | 18.0 ms (54.9 ms) | 135.7 ms (333.2 ms) | 18.0 s | 249 MB |
| PostgreSQL | 68.1 ms (663.6 ms) | 702 us (1283 us) | 8229 us (40.2 ms) | 120.9 ms (285.3 ms) | 1.7 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 46 MB, 62051 sets of inputs

All 6 systems gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 61 us (1643 us) | 3.27 us (5.82 us) | 17 us (113 us) | 1184 us (9782 us) | 0.1 s | - |
| Differential dataflow, in process | 5091 us (129.4 ms) | 345 us (1049 us) | 2468 us (11.1 ms) | 76.3 ms (537.5 ms) | 1.1 s | - |
| Cinderblock | 402 us (10.9 ms) | 66 us (202 us) | 169 us (686 us) | 6107 us (42.0 ms) | 1.4 s | 73 MB |
| Redis (script) | 22.0 ms (780.9 ms) | 141 us (583 us) | 5125 us (56.1 ms) | 324.3 ms (2135.5 ms) | 9.5 s | 293 MB |
| FalkorDB | 55.9 ms (1250.4 ms) | 3009 us (9576 us) | 13.5 ms (82.5 ms) | 324.1 ms (2124.4 ms) | 18.6 s | 281 MB |
| PostgreSQL | 55.5 ms (1760.0 ms) | 645 us (1944 us) | 7619 us (59.8 ms) | 358.4 ms (2182.4 ms) | 2.0 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 6.9 s, 1376 MB, 240 bytes per item.

Of this, history: 392 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 26.8 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 29.8 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 27.7 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 28.1 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 26.5 ms |
| package quote | 95 | 2759498 | 4002114 | 1299.4 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 1488.4 ms |
| package syn | 348 | 2740318 | 3975616 | 1401.2 ms |
| package serde | 313 | 2362344 | 3392076 | 1355.9 ms |
| package itoa | 38 | 2229420 | 3128696 | 1113.7 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 913.7 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 905.2 ms |
| package thiserror | 98 | 2018542 | 2928110 | 1010.6 ms |

985 of kind advisory: median 39.1 us, p99 116.8 ms, slowest 908.1 ms

177128 of kind package: median 5.5 us, p99 3.1 ms, slowest 1722.2 ms

Removing package quote for real: 4002114 void items in 944.3 ms
