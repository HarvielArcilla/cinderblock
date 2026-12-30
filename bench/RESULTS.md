# Raw results

Two runs of `run.sh`, one after the other, with version 0.3.0 on 2026-12-30. The machine was slower in the second run.
The tables with Delete/Rederive, Backward/Forward and Rounds are in process, without a network.
"Stopped" means that the time limit of 30 s was reached, and the means are of the operations done until then.

# Run 1

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 41 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.13 us (0.45 us) | 0.46 us (1.08 us) | 1.55 us (14 us) | 1.16 us (7.17 us) | 13 us (162 us) | 0.1 s | - |
| Differential dataflow, in process | 0.45 us (0.95 us) | 307 us (1328 us) | 1451 us (8818 us) | 935 us (4167 us) | 4414 us (27.6 ms) | 1.0 s | - |
| Cinderblock | 47 us (97 us) | 56 us (105 us) | 58 us (134 us) | 55 us (105 us) | 94 us (472 us) | 1.5 s | 77 MB |
| Redis (script) | 50 us (109 us) | 114 us (272 us) | 298 us (2266 us) | 428 us (4008 us) | 4250 us (47.2 ms) | 7.9 s | 226 MB |
| FalkorDB | 179 us (321 us) | 6209 us (13.5 ms) | 22.9 ms (116.5 ms) | 19.6 ms (124.6 ms) | 68.6 ms (335.9 ms) | 12.7 s | 217 MB |
| PostgreSQL | 104 us (201 us) | 581 us (947 us) | 2155 us (13.9 ms) | 2981 us (18.4 ms) | 15.5 ms (138.3 ms) | 1.6 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 51 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 68 us (911 us) | 1.42 us (3.03 us) | 39 us (186 us) | 661 us (1866 us) | 0.2 s | - |
| Differential dataflow, in process | 5774 us (43.7 ms) | 417 us (818 us) | 2466 us (11.2 ms) | 21.4 ms (65.9 ms) | 1.0 s | - |
| Cinderblock | 398 us (3641 us) | 93 us (284 us) | 214 us (730 us) | 1863 us (4687 us) | 1.7 s | 86 MB |
| Redis (script) | 23.4 ms (267.1 ms) | 258 us (729 us) | 4819 us (24.3 ms) | 88.0 ms (265.0 ms) | 11.3 s | 290 MB |
| FalkorDB | 74.1 ms (469.9 ms) | 6612 us (16.2 ms) | 16.5 ms (43.7 ms) | 119.0 ms (342.9 ms) | 18.2 s | 248 MB |
| PostgreSQL | 63.8 ms (589.6 ms) | 695 us (1633 us) | 8029 us (37.7 ms) | 111.7 ms (272.1 ms) | 2.2 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 46 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 43 us (1205 us) | 0.58 us (2.10 us) | 11 us (88 us) | 1025 us (9119 us) | 0.1 s | - |
| Differential dataflow, in process | 4961 us (130.8 ms) | 324 us (977 us) | 2380 us (11.5 ms) | 75.9 ms (380.2 ms) | 1.0 s | - |
| Cinderblock | 235 us (6267 us) | 49 us (111 us) | 106 us (381 us) | 3673 us (23.6 ms) | 1.3 s | 76 MB |
| Redis (script) | 22.5 ms (779.6 ms) | 141 us (529 us) | 5315 us (30.7 ms) | 300.1 ms (2118.7 ms) | 9.4 s | 287 MB |
| FalkorDB | 57.2 ms (1258.5 ms) | 3088 us (10.1 ms) | 14.2 ms (79.4 ms) | 328.6 ms (2078.5 ms) | 19.6 s | 281 MB |
| PostgreSQL | 49.6 ms (1694.7 ms) | 666 us (2283 us) | 7360 us (56.9 ms) | 336.8 ms (2103.5 ms) | 2.4 s | - |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 53760 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.11 us (0.44 us) | 0.43 us (1.01 us) | 1.49 us (14 us) | 1.06 us (3.86 us) | 12 us (109 us) | 0.1 s | - |
| Delete/Rederive | 0.09 us (1.71 us) | 1.05 us (4.63 us) | 1.96 us (19 us) | 7965 us (33.7 ms) | 20.6 ms (37.5 ms) | 0.0 s | - |
| Backward/Forward | 0.15 us (0.53 us) | 0.96 us (2.19 us) | 2.55 us (23 us) | 523 us (4840 us) | 3556 us (19.8 ms) | 0.0 s | - |
| Rounds | 0.09 us (0.40 us) | 1.02 us (4.51 us) | 5.88 us (70 us) | 7.25 us (70 us) | 104 us (1131 us) | 0.1 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 777407 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 66 us (975 us) | 1.45 us (2.73 us) | 38 us (188 us) | 669 us (1827 us) | 0.2 s | - |
| Delete/Rederive | 62 us (830 us) | 2.10 us (34 us) | 44 us (257 us) | 903 us (2537 us) | 0.1 s | - |
| Backward/Forward | 119 us (1283 us) | 8.12 us (100 us) | 872 us (4288 us) | 11.5 ms (25.7 ms) | 0.1 s | - |
| Rounds | 117 us (1277 us) | 2.53 us (5.06 us) | 130 us (756 us) | 2377 us (5302 us) | 0.1 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 24376 more for a moment, 2971651 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 41 us (1209 us) | 0.55 us (2.05 us) | 11 us (98 us) | 1012 us (7788 us) | 0.1 s | - |
| Delete/Rederive | 32 us (945 us) | 42 us (1592 us) | 30 us (432 us) | 1187 us (8944 us) | 0.0 s | - |
| Backward/Forward | 41 us (1330 us) | 28 us (532 us) | 145 us (1113 us) | 4692 us (23.3 ms) | 0.0 s | - |
| Rounds | 113 us (3869 us) | 1.66 us (16 us) | 38 us (387 us) | 4033 us (28.8 ms) | 0.1 s | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 298533 more for a moment, 3428635 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 20 us (213 us) | 1.04 us (9.63 us) | 658 us (1526 us) | 0.2 s | - |
| Delete/Rederive (stopped) | 25 us (310 us) | 65.3 ms (118.0 ms) | 69.7 ms (109.2 ms) | 0.1 s | - |
| Backward/Forward | 44 us (492 us) | 5143 us (14.1 ms) | 24.8 ms (33.3 ms) | 0.1 s | - |
| Rounds | 153 us (1868 us) | 5.55 us (88 us) | 6642 us (12.9 ms) | 0.1 s | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 463591 more for a moment, 8723357 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 61 us (938 us) | 6.42 us (63 us) | 25 us (194 us) | 3079 us (7116 us) | 0.4 s | - |
| Delete/Rederive (stopped) | 37 us (431 us) | 56.0 ms (127.4 ms) | 64.4 ms (132.9 ms) | 59.9 ms (115.8 ms) | 0.1 s | - |
| Backward/Forward (stopped) | 37 us (417 us) | 54.3 ms (106.5 ms) | 73.0 ms (104.6 ms) | 76.3 ms (112.6 ms) | 0.1 s | - |
| Rounds | 228 us (2825 us) | 17 us (137 us) | 52 us (221 us) | 11.2 ms (14.3 ms) | 0.1 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 7.2 s, 1376 MB, 240 bytes per item.

Of this, history: 392 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 20.3 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 20.8 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 20.8 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 20.5 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 20.4 ms |
| package quote | 95 | 2759498 | 4002114 | 969.1 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 1041.8 ms |
| package syn | 348 | 2740318 | 3975616 | 1312.5 ms |
| package serde | 313 | 2362344 | 3392076 | 1150.6 ms |
| package itoa | 38 | 2229420 | 3128696 | 730.5 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 1077.1 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 865.2 ms |
| package thiserror | 98 | 2018542 | 2928110 | 866.6 ms |

985 of kind advisory: median 29.7 us, p99 67.7 ms, slowest 521.5 ms

177128 of kind package: median 4.4 us, p99 2.5 ms, slowest 1377.7 ms

Removing package quote for real: 4002114 void items in 648.0 ms

# Run 2

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 41 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.11 us (0.44 us) | 0.43 us (1.05 us) | 1.66 us (14 us) | 1.10 us (3.86 us) | 13 us (149 us) | 0.1 s | - |
| Differential dataflow, in process | 0.51 us (1.24 us) | 340 us (1515 us) | 1619 us (9508 us) | 1049 us (5169 us) | 4993 us (44.8 ms) | 1.1 s | - |
| Cinderblock | 45 us (92 us) | 53 us (101 us) | 54 us (118 us) | 52 us (99 us) | 87 us (347 us) | 1.3 s | 77 MB |
| Redis (script) | 49 us (105 us) | 117 us (256 us) | 310 us (2197 us) | 433 us (3891 us) | 4462 us (49.5 ms) | 8.2 s | 225 MB |
| FalkorDB | 188 us (370 us) | 6864 us (15.4 ms) | 24.8 ms (122.5 ms) | 21.4 ms (135.6 ms) | 76.2 ms (373.0 ms) | 14.3 s | 196 MB |
| PostgreSQL | 113 us (287 us) | 591 us (1136 us) | 2345 us (15.9 ms) | 3648 us (24.7 ms) | 19.2 ms (164.7 ms) | 1.9 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 51 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 131 us (2108 us) | 2.17 us (4.79 us) | 64 us (355 us) | 1138 us (3199 us) | 0.3 s | - |
| Differential dataflow, in process | 8094 us (59.0 ms) | 573 us (884 us) | 3553 us (13.5 ms) | 30.1 ms (69.0 ms) | 1.4 s | - |
| Cinderblock | 551 us (4583 us) | 118 us (316 us) | 283 us (1043 us) | 2529 us (7284 us) | 2.1 s | 86 MB |
| Redis (script) | 23.8 ms (220.3 ms) | 276 us (606 us) | 5016 us (27.1 ms) | 85.1 ms (233.8 ms) | 12.9 s | 294 MB |
| FalkorDB | 81.0 ms (505.4 ms) | 7029 us (13.7 ms) | 18.1 ms (47.5 ms) | 128.6 ms (300.0 ms) | 18.9 s | 250 MB |
| PostgreSQL | 76.2 ms (767.9 ms) | 803 us (2785 us) | 9068 us (44.0 ms) | 137.9 ms (365.5 ms) | 2.4 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 46 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 76 us (2182 us) | 0.81 us (3.23 us) | 17 us (141 us) | 1704 us (13.3 ms) | 0.2 s | - |
| Differential dataflow, in process | 6045 us (163.2 ms) | 448 us (1386 us) | 3237 us (17.9 ms) | 90.3 ms (400.3 ms) | 1.9 s | - |
| Cinderblock | 322 us (9097 us) | 62 us (237 us) | 160 us (787 us) | 5295 us (32.0 ms) | 2.0 s | 76 MB |
| Redis (script) | 30.4 ms (1037.3 ms) | 160 us (568 us) | 6170 us (31.8 ms) | 405.0 ms (2813.5 ms) | 11.5 s | 272 MB |
| FalkorDB | 73.0 ms (1551.6 ms) | 3633 us (13.4 ms) | 17.0 ms (114.1 ms) | 434.4 ms (2857.9 ms) | 25.5 s | 328 MB |
| PostgreSQL | 54.1 ms (1904.7 ms) | 724 us (2584 us) | 8925 us (71.6 ms) | 385.3 ms (2148.4 ms) | 2.2 s | - |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 53760 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.12 us (0.45 us) | 0.44 us (1.04 us) | 1.65 us (15 us) | 1.06 us (3.90 us) | 13 us (117 us) | 0.1 s | - |
| Delete/Rederive | 0.12 us (2.78 us) | 1.34 us (6.93 us) | 2.82 us (30 us) | 11.6 ms (56.6 ms) | 29.9 ms (56.7 ms) | 0.1 s | - |
| Backward/Forward | 0.21 us (0.59 us) | 1.22 us (2.64 us) | 3.32 us (35 us) | 536 us (4965 us) | 3864 us (19.7 ms) | 0.1 s | - |
| Rounds | 0.11 us (0.43 us) | 1.28 us (6.63 us) | 6.90 us (105 us) | 9.13 us (90 us) | 132 us (1492 us) | 0.1 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 777407 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 77 us (1125 us) | 1.86 us (3.42 us) | 51 us (273 us) | 879 us (2331 us) | 0.2 s | - |
| Delete/Rederive | 58 us (784 us) | 1.19 us (3.04 us) | 40 us (224 us) | 834 us (2585 us) | 0.1 s | - |
| Backward/Forward | 153 us (1887 us) | 10 us (114 us) | 1021 us (5187 us) | 14.5 ms (38.6 ms) | 0.1 s | - |
| Rounds | 122 us (1539 us) | 3.14 us (6.88 us) | 151 us (834 us) | 2720 us (5882 us) | 0.2 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 24376 more for a moment, 2971651 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 49 us (1445 us) | 0.72 us (2.67 us) | 14 us (116 us) | 1277 us (9539 us) | 0.1 s | - |
| Delete/Rederive | 32 us (924 us) | 45 us (1689 us) | 32 us (412 us) | 1186 us (8922 us) | 0.0 s | - |
| Backward/Forward | 43 us (1202 us) | 28 us (530 us) | 151 us (1138 us) | 5112 us (27.8 ms) | 0.0 s | - |
| Rounds | 113 us (3857 us) | 1.98 us (18 us) | 40 us (386 us) | 4106 us (28.8 ms) | 0.1 s | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 298533 more for a moment, 3428635 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 22 us (229 us) | 1.14 us (8.95 us) | 722 us (1827 us) | 0.2 s | - |
| Delete/Rederive (stopped) | 26 us (318 us) | 61.3 ms (121.9 ms) | 63.4 ms (161.2 ms) | 0.1 s | - |
| Backward/Forward | 36 us (401 us) | 3292 us (9764 us) | 19.7 ms (26.6 ms) | 0.1 s | - |
| Rounds | 103 us (1203 us) | 4.14 us (72 us) | 4384 us (6998 us) | 0.1 s | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 463591 more for a moment, 8723357 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 45 us (534 us) | 5.11 us (50 us) | 19 us (96 us) | 2348 us (5274 us) | 0.5 s | - |
| Delete/Rederive (stopped) | 34 us (373 us) | 49.7 ms (76.0 ms) | 55.3 ms (73.4 ms) | 55.0 ms (76.3 ms) | 0.1 s | - |
| Backward/Forward (stopped) | 46 us (531 us) | 67.7 ms (115.6 ms) | 93.3 ms (114.9 ms) | 97.7 ms (124.0 ms) | 0.1 s | - |
| Rounds | 169 us (2088 us) | 15 us (106 us) | 42 us (181 us) | 9083 us (12.9 ms) | 0.1 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 6.5 s, 1376 MB, 240 bytes per item.

Of this, history: 392 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 19.4 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 21.3 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 21.1 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 21.3 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 20.2 ms |
| package quote | 95 | 2759498 | 4002114 | 908.7 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 932.0 ms |
| package syn | 348 | 2740318 | 3975616 | 923.7 ms |
| package serde | 313 | 2362344 | 3392076 | 833.9 ms |
| package itoa | 38 | 2229420 | 3128696 | 706.2 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 781.6 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 838.2 ms |
| package thiserror | 98 | 2018542 | 2928110 | 649.9 ms |

985 of kind advisory: median 27.2 us, p99 68.2 ms, slowest 488.9 ms

177128 of kind package: median 3.7 us, p99 2.0 ms, slowest 1125.5 ms

Removing package quote for real: 4002114 void items in 633.6 ms
