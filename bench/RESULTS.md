# Raw results

Two runs of `run.sh`, one after the other, with version 0.6.0 on 2026-12-31.
The tables with Delete/Rederive, Backward/Forward and Rounds are in process, without a network. For these tables, the systems
took turns, and the shortest time of each operation counts: 15 turns, or 3 for the last two workloads, the same number for all systems.
The tables about groups of changes had 3 turns.

# Run 1

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 23 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.04 us (0.15 us) | 0.48 us (1.02 us) | 0.90 us (5.36 us) | 0.68 us (2.17 us) | 4.76 us (38 us) | 80.0 ms | - |
| Differential dataflow, in process | 0.43 us (0.80 us) | 212 us (909 us) | 1007 us (6271 us) | 647 us (2944 us) | 3116 us (17.8 ms) | 771.8 ms | - |
| Cinderblock | 26 us (56 us) | 31 us (64 us) | 33 us (75 us) | 31 us (61 us) | 55 us (262 us) | 849.4 ms | 65 MB |
| Redis (script) | 28 us (65 us) | 73 us (166 us) | 222 us (1742 us) | 313 us (3221 us) | 3629 us (44.4 ms) | 4874.4 ms | 227 MB |
| FalkorDB | 102 us (199 us) | 4461 us (8172 us) | 17.5 ms (88.1 ms) | 14.8 ms (97.0 ms) | 52.1 ms (251.6 ms) | 8848.0 ms | 165 MB |
| PostgreSQL | 56 us (117 us) | 325 us (568 us) | 1227 us (8368 us) | 1866 us (11.8 ms) | 10.5 ms (100.5 ms) | 985.4 ms | - |

A recursive query for 300 of these removals. On average, 4 items become void.

| Mean time | One query | Items that it finds | Stopped after 10 s |
|---|---|---|---|
| FalkorDB | 7012.1 ms | 279 | 7 of 10 |
| PostgreSQL | 258.5 ms | 52450 | 0 of 238 |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 30 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 26 us (308 us) | 0.96 us (2.65 us) | 12 us (67 us) | 205 us (805 us) | 124.9 ms | - |
| Differential dataflow, in process | 4744 us (33.2 ms) | 299 us (557 us) | 2126 us (9162 us) | 18.2 ms (35.8 ms) | 803.8 ms | - |
| Cinderblock | 350 us (4098 us) | 62 us (531 us) | 162 us (563 us) | 1661 us (4415 us) | 1409.5 ms | 70 MB |
| Redis (script) | 18.3 ms (212.7 ms) | 172 us (421 us) | 3754 us (21.8 ms) | 62.9 ms (175.7 ms) | 7424.2 ms | 296 MB |
| FalkorDB | 58.9 ms (343.5 ms) | 4933 us (7342 us) | 12.5 ms (34.9 ms) | 95.9 ms (231.5 ms) | 13731.8 ms | 251 MB |
| PostgreSQL | 50.4 ms (460.1 ms) | 546 us (1698 us) | 6397 us (33.7 ms) | 89.4 ms (214.0 ms) | 1415.1 ms | - |

A recursive query for 300 of these removals. On average, 628 items become void.

| Mean time | One query | Items that it finds | Stopped after 10 s |
|---|---|---|---|
| FalkorDB | 4086 us | 1117 | 0 of 300 |
| PostgreSQL | 4175 us | 1117 | 0 of 300 |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 28 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 25 us (676 us) | 0.74 us (4.17 us) | 3.98 us (25 us) | 363 us (2302 us) | 56.4 ms | - |
| Differential dataflow, in process | 3388 us (93.0 ms) | 237 us (739 us) | 1697 us (7593 us) | 51.3 ms (262.7 ms) | 744.3 ms | - |
| Cinderblock | 197 us (4752 us) | 34 us (78 us) | 72 us (273 us) | 3206 us (23.7 ms) | 946.5 ms | 71 MB |
| Redis (script) | 15.4 ms (523.1 ms) | 86 us (296 us) | 3329 us (21.0 ms) | 223.0 ms (1588.3 ms) | 6149.2 ms | 305 MB |
| FalkorDB | 41.0 ms (899.9 ms) | 2176 us (7386 us) | 9810 us (57.4 ms) | 230.0 ms (1504.3 ms) | 12945.6 ms | 280 MB |
| PostgreSQL | 35.0 ms (1159.3 ms) | 470 us (1449 us) | 5729 us (39.4 ms) | 238.6 ms (1496.3 ms) | 1356.2 ms | - |

A recursive query for 300 of these removals. On average, 4 items become void.

| Mean time | One query | Items that it finds | Stopped after 10 s |
|---|---|---|---|
| FalkorDB | 231.5 ms | 116 | 6 of 300 |
| PostgreSQL | 3370 us | 859 | 0 of 300 |

## Many clients

| System | Clients | Operations per second | Reads: median | p99 | Changes: median | p99 |
|---|---|---|---|---|---|---|
| Cinderblock | 1 | 32833 | 29 us | 58 us | 33 us | 76 us |
| Cinderblock | 4 | 159134 | 12 us | 105 us | 24 us | 133 us |
| Cinderblock | 16 | 178724 | 61 us | 555 us | 72 us | 793 us |
| Cinderblock | 64 | 161862 | 225 us | 1427 us | 392 us | 10066 us |
| Redis (script) | 1 | 14926 | 29 us | 60 us | 95 us | 4210 us |
| Redis (script) | 4 | 23282 | 47 us | 1536 us | 131 us | 4832 us |
| Redis (script) | 16 | 25169 | 186 us | 5439 us | 330 us | 8685 us |
| Redis (script) | 64 | 20866 | 1403 us | 31108 us | 1609 us | 31783 us |
| PostgreSQL | 1 | 3611 | 46 us | 126 us | 1083 us | 16806 us |
| PostgreSQL | 4 | 3616 | 23 us | 2301 us | 6935 us | 37956 us |
| PostgreSQL | 16 | 3376 | 29 us | 2838 us | 41073 us | 110879 us |
| PostgreSQL | 64 | 2841 | 26 us | 4669 us | 188371 us | 585637 us |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 43114 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.03 us (0.04 us) | 0.35 us (0.66 us) | 0.70 us (5.12 us) | 0.49 us (1.71 us) | 4.11 us (34 us) | 70.6 ms | - |
| Delete/Rederive | 0.05 us (0.95 us) | 0.61 us (2.62 us) | 1.13 us (11 us) | 4953 us (19.1 ms) | 13.0 ms (24.2 ms) | 39.4 ms | - |
| Backward/Forward | 0.12 us (0.32 us) | 0.59 us (1.11 us) | 1.92 us (19 us) | 335 us (2939 us) | 2350 us (13.0 ms) | 39.2 ms | - |
| Rounds | 0.04 us (0.08 us) | 0.58 us (2.27 us) | 2.72 us (30 us) | 4.27 us (40 us) | 61 us (617 us) | 61.9 ms | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 587692 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 23 us (238 us) | 0.63 us (1.02 us) | 9.56 us (47 us) | 165 us (571 us) | 96.8 ms | - |
| Delete/Rederive | 32 us (387 us) | 0.57 us (1.15 us) | 18 us (95 us) | 355 us (1010 us) | 50.6 ms | - |
| Backward/Forward | 62 us (609 us) | 4.34 us (38 us) | 554 us (2803 us) | 7689 us (16.8 ms) | 48.5 ms | - |
| Rounds | 70 us (854 us) | 1.41 us (3.44 us) | 70 us (391 us) | 1354 us (3083 us) | 96.5 ms | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 48 more for a moment, 1793614 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 24 us (804 us) | 0.31 us (1.18 us) | 3.78 us (25 us) | 352 us (2600 us) | 52.7 ms | - |
| Delete/Rederive | 25 us (849 us) | 37 us (1308 us) | 22 us (361 us) | 924 us (7647 us) | 34.7 ms | - |
| Backward/Forward | 30 us (941 us) | 24 us (483 us) | 133 us (1039 us) | 3945 us (18.5 ms) | 34.1 ms | - |
| Rounds | 87 us (3055 us) | 1.25 us (11 us) | 27 us (261 us) | 2990 us (20.5 ms) | 68.4 ms | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 234217 more for a moment, 2745465 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 12 us (134 us) | 0.77 us (7.28 us) | 505 us (1286 us) | 104.7 ms | - |
| Delete/Rederive | 11 us (99 us) | 34.7 ms (39.1 ms) | 37.3 ms (39.4 ms) | 43.8 ms | - |
| Backward/Forward | 17 us (180 us) | 1885 us (5098 us) | 11.3 ms (13.7 ms) | 42.0 ms | - |
| Rounds | 68 us (754 us) | 2.19 us (35 us) | 2423 us (3627 us) | 50.4 ms | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 501953 more for a moment, 8220270 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 19 us (208 us) | 1.95 us (18 us) | 7.00 us (29 us) | 960 us (1587 us) | 122.1 ms | - |
| Delete/Rederive | 19 us (198 us) | 31.0 ms (35.2 ms) | 34.4 ms (35.1 ms) | 34.4 ms (35.6 ms) | 44.1 ms | - |
| Backward/Forward | 21 us (219 us) | 26.6 ms (40.4 ms) | 36.5 ms (40.4 ms) | 38.7 ms (42.4 ms) | 41.5 ms | - |
| Rounds | 89 us (971 us) | 6.18 us (49 us) | 18 us (84 us) | 3540 us (4204 us) | 53.0 ms | - |

## Groups of changes: AI agent memory

All 6 gave the same answers.

| Mean time for a group of | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|
| Cinderblock, in process | 16 us | 39 us | 405 us | 8128 us |
| Differential dataflow, 1 worker | 6743 us | 13.4 ms | 90.6 ms | 362.8 ms |
| Differential dataflow, 2 workers | 5082 us | 9313 us | 54.1 ms | 235.6 ms |
| Delete/Rederive | 12.7 ms | 28.2 ms | 35.1 ms | 78.7 ms |
| Backward/Forward | 2629 us | 7049 us | 27.3 ms | 74.7 ms |
| Rounds | 159 us | 235 us | 3521 us | 27.9 ms |

## Groups of changes: Data and ML lineage

All 6 gave the same answers.

| Mean time for a group of | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|
| Cinderblock, in process | 8.41 us | 37 us | 599 us | 11.0 ms |
| Differential dataflow, 1 worker | 964 us | 2585 us | 26.2 ms | 195.6 ms |
| Differential dataflow, 2 workers | 853 us | 1808 us | 15.0 ms | 115.2 ms |
| Delete/Rederive | 8.86 us | 38 us | 1525 us | 100.8 ms |
| Backward/Forward | 218 us | 496 us | 7047 us | 57.7 ms |
| Rounds | 35 us | 145 us | 2283 us | 29.6 ms |

## Groups of changes: Rust packages (real)

All 6 gave the same answers.

| Mean time for a group of | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|
| Cinderblock, in process | 4.54 us | 46 us | 505 us | 8155 us |
| Differential dataflow, 1 worker | 1198 us | 20.6 ms | 68.4 ms | 424.0 ms |
| Differential dataflow, 2 workers | 1800 us | 12.9 ms | 45.0 ms | 269.8 ms |
| Delete/Rederive | 28 us | 2985 us | 20.7 ms | 75.1 ms |
| Backward/Forward | 53 us | 768 us | 4569 us | 49.0 ms |
| Rounds | 11 us | 452 us | 2829 us | 44.6 ms |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 6.9 s, 888 MB, 155 bytes per item, 33 per item or basis.

Of this, history: 246 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 9.5 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 13.4 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 10.8 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 10.9 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 9.8 ms |
| package quote | 95 | 2759498 | 4002114 | 610.2 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 641.4 ms |
| package syn | 348 | 2740318 | 3975616 | 588.5 ms |
| package serde | 313 | 2362344 | 3392076 | 570.0 ms |
| package itoa | 38 | 2229420 | 3128696 | 479.7 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 527.0 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 454.7 ms |
| package thiserror | 98 | 2018542 | 2928110 | 447.8 ms |

985 of kind advisory: median 15.4 us, p99 76.2 ms, slowest 485.3 ms

177128 of kind package: median 1.5 us, p99 0.9 ms, slowest 929.3 ms

Removing package quote for real: 4002114 void items in 360.8 ms
## Pauses

Loaded with 21490166 commands in 54 s.

```
items:6000268
versions:6000268
valid:5896988
shared_sets:2075909
graph_bytes:673729936
history_bytes:261086232
name_bytes:447177868
log_bytes:1475827730
```

| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |
|---|---|---|---|---|---|---|---|---|
| nothing | 0.00 s | 1.00 s | 0.011 ms | 0.2 ms | 0.9 ms | 0.013 ms | 0.2 ms | 1.5 ms |
| dry run | 0.69 s | 0.94 s | 0.010 ms | 3.1 ms | 5.9 ms | 0.014 ms | 3.9 ms | 7.9 ms |
| removal | 1.01 s | 2.25 s | 0.014 ms | 1.5 ms | 7.7 ms | 0.019 ms | 1.3 ms | 6.3 ms |
| restore, all names | 1.60 s | 2.43 s | 0.008 ms | 3.5 ms | 8.9 ms | 0.013 ms | 4.0 ms | 11.9 ms |
| removal, all names | 1.54 s | 1.99 s | 0.010 ms | 3.9 ms | 12.6 ms | 0.019 ms | 4.1 ms | 15.4 ms |

## A graph with 1000000 items

1198800 bases, 1698288 inputs. Built in 0 s. 0.06 GB of memory, 61 bytes per item, 28 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.4 us, 2.2 us | | |
| all sources of 1 million items | 1000000 | 56.7 ms | 220.3 ms | 107.2 ms |

## A graph with 10000000 items

11988000 bases, 16982880 inputs. Built in 2 s. 0.60 GB of memory, 60 bytes per item, 27 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.7 us, 4.0 us | | |
| all sources of 1 million items | 1000000 | 65.5 ms | 190.8 ms | 108.8 ms |
| all sources of 5 million items | 5000000 | 521.4 ms | 1270.1 ms | 751.6 ms |

## A graph with 100000000 items

119880000 bases, 169828800 inputs. Built in 22 s. 4.76 GB of memory, 48 bytes per item, 22 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.8 us, 3.3 us | | |
| all sources of 1 million items | 1000000 | 63.9 ms | 177.5 ms | 89.6 ms |
| all sources of 5 million items | 5000000 | 530.1 ms | 1341.9 ms | 804.2 ms |

# Run 2

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 23 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.04 us (0.15 us) | 0.51 us (1.06 us) | 0.91 us (5.79 us) | 0.73 us (2.47 us) | 5.03 us (38 us) | 81.5 ms | - |
| Differential dataflow, in process | 0.48 us (0.92 us) | 225 us (980 us) | 1083 us (7521 us) | 701 us (3468 us) | 3421 us (18.6 ms) | 850.8 ms | - |
| Cinderblock | 31 us (60 us) | 36 us (70 us) | 40 us (116 us) | 36 us (70 us) | 65 us (304 us) | 935.5 ms | 65 MB |
| Redis (script) | 28 us (61 us) | 70 us (151 us) | 215 us (1768 us) | 295 us (3062 us) | 3510 us (36.6 ms) | 5172.0 ms | 226 MB |
| FalkorDB | 102 us (198 us) | 4493 us (8040 us) | 17.6 ms (86.8 ms) | 14.9 ms (93.7 ms) | 52.3 ms (249.0 ms) | 8821.2 ms | 191 MB |
| PostgreSQL | 58 us (122 us) | 351 us (609 us) | 1262 us (7629 us) | 1941 us (12.6 ms) | 11.0 ms (103.4 ms) | 1039.4 ms | - |

A recursive query for 300 of these removals. On average, 4 items become void.

| Mean time | One query | Items that it finds | Stopped after 10 s |
|---|---|---|---|
| FalkorDB | 7012.9 ms | 279 | 7 of 10 |
| PostgreSQL | 305.1 ms | 51410 | 0 of 202 |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 30 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 38 us (421 us) | 1.12 us (1.73 us) | 16 us (79 us) | 295 us (1007 us) | 174.0 ms | - |
| Differential dataflow, in process | 4892 us (35.8 ms) | 319 us (614 us) | 2257 us (9508 us) | 18.7 ms (37.4 ms) | 1168.7 ms | - |
| Cinderblock | 333 us (3772 us) | 55 us (153 us) | 157 us (598 us) | 1577 us (3896 us) | 1320.8 ms | 70 MB |
| Redis (script) | 18.2 ms (224.4 ms) | 178 us (611 us) | 3622 us (17.7 ms) | 66.0 ms (223.4 ms) | 7352.7 ms | 291 MB |
| FalkorDB | 60.6 ms (371.1 ms) | 4958 us (7403 us) | 12.7 ms (34.4 ms) | 99.8 ms (256.6 ms) | 12927.7 ms | 250 MB |
| PostgreSQL | 50.4 ms (442.8 ms) | 540 us (904 us) | 6491 us (31.2 ms) | 89.6 ms (214.2 ms) | 1280.8 ms | - |

A recursive query for 300 of these removals. On average, 628 items become void.

| Mean time | One query | Items that it finds | Stopped after 10 s |
|---|---|---|---|
| FalkorDB | 4313 us | 1117 | 0 of 300 |
| PostgreSQL | 4375 us | 1117 | 0 of 300 |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 28 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 23 us (729 us) | 0.34 us (1.32 us) | 3.84 us (23 us) | 334 us (2316 us) | 55.2 ms | - |
| Differential dataflow, in process | 3214 us (85.5 ms) | 227 us (693 us) | 1580 us (7733 us) | 49.0 ms (253.0 ms) | 749.6 ms | - |
| Cinderblock | 197 us (4543 us) | 35 us (72 us) | 69 us (246 us) | 3233 us (24.8 ms) | 911.7 ms | 78 MB |
| Redis (script) | 15.2 ms (543.2 ms) | 82 us (348 us) | 3404 us (21.0 ms) | 215.7 ms (1630.6 ms) | 5496.1 ms | 274 MB |
| FalkorDB | 42.1 ms (905.3 ms) | 2053 us (6862 us) | 9832 us (58.2 ms) | 241.0 ms (1498.2 ms) | 12840.5 ms | 328 MB |
| PostgreSQL | 40.2 ms (1283.1 ms) | 492 us (1676 us) | 6067 us (42.4 ms) | 287.2 ms (2355.4 ms) | 1355.2 ms | - |

A recursive query for 300 of these removals. On average, 4 items become void.

| Mean time | One query | Items that it finds | Stopped after 10 s |
|---|---|---|---|
| FalkorDB | 206.2 ms | 118 | 5 of 296 |
| PostgreSQL | 4222 us | 859 | 0 of 300 |

## Many clients

| System | Clients | Operations per second | Reads: median | p99 | Changes: median | p99 |
|---|---|---|---|---|---|---|
| Cinderblock | 1 | 31101 | 29 us | 65 us | 34 us | 92 us |
| Cinderblock | 4 | 114966 | 22 us | 135 us | 40 us | 177 us |
| Cinderblock | 16 | 173714 | 57 us | 628 us | 71 us | 813 us |
| Cinderblock | 64 | 155227 | 172 us | 1644 us | 429 us | 11271 us |
| Redis (script) | 1 | 14055 | 30 us | 67 us | 102 us | 4655 us |
| Redis (script) | 4 | 19874 | 47 us | 1835 us | 151 us | 5744 us |
| Redis (script) | 16 | 21959 | 200 us | 6610 us | 375 us | 9475 us |
| Redis (script) | 64 | 18859 | 1498 us | 35418 us | 1736 us | 44404 us |
| PostgreSQL | 1 | 3595 | 47 us | 139 us | 1078 us | 15098 us |
| PostgreSQL | 4 | 3664 | 21 us | 2041 us | 7045 us | 39566 us |
| PostgreSQL | 16 | 2852 | 33 us | 2987 us | 48393 us | 147624 us |
| PostgreSQL | 64 | 2648 | 31 us | 6248 us | 204079 us | 602240 us |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 43114 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.03 us (0.04 us) | 0.33 us (0.64 us) | 0.65 us (4.39 us) | 0.44 us (1.40 us) | 3.50 us (30 us) | 67.5 ms | - |
| Delete/Rederive | 0.05 us (0.87 us) | 0.60 us (2.52 us) | 1.12 us (10 us) | 4838 us (18.8 ms) | 12.7 ms (23.1 ms) | 36.6 ms | - |
| Backward/Forward | 0.12 us (0.34 us) | 0.62 us (1.18 us) | 1.95 us (20 us) | 331 us (2879 us) | 2301 us (12.2 ms) | 39.1 ms | - |
| Rounds | 0.04 us (0.11 us) | 0.58 us (2.19 us) | 2.60 us (30 us) | 4.18 us (41 us) | 59 us (569 us) | 62.2 ms | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 587692 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 22 us (240 us) | 0.61 us (1.07 us) | 9.14 us (46 us) | 157 us (585 us) | 91.4 ms | - |
| Delete/Rederive | 32 us (376 us) | 0.56 us (1.14 us) | 18 us (94 us) | 353 us (1023 us) | 50.6 ms | - |
| Backward/Forward | 56 us (491 us) | 4.07 us (37 us) | 524 us (2525 us) | 7057 us (15.8 ms) | 48.4 ms | - |
| Rounds | 67 us (750 us) | 1.30 us (3.20 us) | 64 us (356 us) | 1214 us (2844 us) | 95.4 ms | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 48 more for a moment, 1793614 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 20 us (662 us) | 0.27 us (1.05 us) | 3.30 us (21 us) | 288 us (2095 us) | 49.1 ms | - |
| Delete/Rederive | 20 us (646 us) | 28 us (1105 us) | 19 us (292 us) | 712 us (5618 us) | 31.3 ms | - |
| Backward/Forward | 22 us (719 us) | 18 us (360 us) | 97 us (734 us) | 3014 us (14.6 ms) | 30.7 ms | - |
| Rounds | 82 us (2832 us) | 0.96 us (8.49 us) | 25 us (234 us) | 2748 us (18.9 ms) | 59.7 ms | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 234217 more for a moment, 2745465 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 11 us (118 us) | 0.69 us (6.79 us) | 471 us (1379 us) | 100.9 ms | - |
| Delete/Rederive | 12 us (107 us) | 35.4 ms (52.0 ms) | 38.0 ms (51.5 ms) | 42.1 ms | - |
| Backward/Forward | 16 us (172 us) | 1864 us (4888 us) | 10.6 ms (12.9 ms) | 40.8 ms | - |
| Rounds | 69 us (768 us) | 2.18 us (36 us) | 2421 us (3417 us) | 55.7 ms | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 501953 more for a moment, 8220270 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 20 us (235 us) | 2.11 us (19 us) | 7.39 us (33 us) | 999 us (1738 us) | 139.5 ms | - |
| Delete/Rederive | 23 us (249 us) | 34.9 ms (50.2 ms) | 38.7 ms (49.8 ms) | 38.7 ms (50.0 ms) | 44.0 ms | - |
| Backward/Forward | 25 us (287 us) | 31.0 ms (60.4 ms) | 43.5 ms (60.4 ms) | 45.2 ms (69.6 ms) | 43.1 ms | - |
| Rounds | 128 us (1377 us) | 8.57 us (68 us) | 24 us (108 us) | 5280 us (6562 us) | 74.6 ms | - |

## Groups of changes: AI agent memory

All 6 gave the same answers.

| Mean time for a group of | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|
| Cinderblock, in process | 26 us | 62 us | 668 us | 12.2 ms |
| Differential dataflow, 1 worker | 8398 us | 16.7 ms | 112.3 ms | 412.4 ms |
| Differential dataflow, 2 workers | 6672 us | 11.6 ms | 71.6 ms | 286.0 ms |
| Delete/Rederive | 15.0 ms | 36.6 ms | 42.9 ms | 102.5 ms |
| Backward/Forward | 3166 us | 9075 us | 35.2 ms | 99.3 ms |
| Rounds | 201 us | 287 us | 4787 us | 40.3 ms |

## Groups of changes: Data and ML lineage

All 6 gave the same answers.

| Mean time for a group of | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|
| Cinderblock, in process | 10 us | 43 us | 718 us | 15.3 ms |
| Differential dataflow, 1 worker | 1268 us | 3674 us | 32.8 ms | 219.1 ms |
| Differential dataflow, 2 workers | 1101 us | 2411 us | 19.0 ms | 169.4 ms |
| Delete/Rederive | 8.50 us | 34 us | 2132 us | 139.9 ms |
| Backward/Forward | 201 us | 522 us | 8686 us | 87.9 ms |
| Rounds | 51 us | 216 us | 4079 us | 45.2 ms |

## Groups of changes: Rust packages (real)

All 6 gave the same answers.

| Mean time for a group of | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|
| Cinderblock, in process | 5.31 us | 57 us | 650 us | 9666 us |
| Differential dataflow, 1 worker | 1712 us | 28.0 ms | 94.3 ms | 458.8 ms |
| Differential dataflow, 2 workers | 1594 us | 15.1 ms | 55.9 ms | 337.0 ms |
| Delete/Rederive | 32 us | 3620 us | 27.2 ms | 97.2 ms |
| Backward/Forward | 64 us | 1017 us | 5618 us | 62.1 ms |
| Rounds | 35 us | 513 us | 3582 us | 55.0 ms |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 7.8 s, 888 MB, 155 bytes per item, 33 per item or basis.

Of this, history: 246 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 19.2 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 23.2 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 20.9 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 20.1 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 17.8 ms |
| package quote | 95 | 2759498 | 4002114 | 792.0 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 866.9 ms |
| package syn | 348 | 2740318 | 3975616 | 706.8 ms |
| package serde | 313 | 2362344 | 3392076 | 627.0 ms |
| package itoa | 38 | 2229420 | 3128696 | 566.8 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 672.0 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 578.6 ms |
| package thiserror | 98 | 2018542 | 2928110 | 537.6 ms |

985 of kind advisory: median 19.6 us, p99 96.0 ms, slowest 630.6 ms

177128 of kind package: median 1.9 us, p99 1.3 ms, slowest 1356.7 ms

Removing package quote for real: 4002114 void items in 630.7 ms
## Pauses

Loaded with 21490166 commands in 74 s.

```
items:6000268
versions:6000268
valid:5896988
shared_sets:2075909
graph_bytes:673729936
history_bytes:262280928
name_bytes:447177868
log_bytes:1475827730
```

| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |
|---|---|---|---|---|---|---|---|---|
| nothing | 0.00 s | 1.00 s | 0.011 ms | 0.4 ms | 3.0 ms | 0.015 ms | 0.1 ms | 2.4 ms |
| dry run | 0.79 s | 2.31 s | 0.010 ms | 0.5 ms | 5.3 ms | 0.026 ms | 0.6 ms | 6.5 ms |
| removal | 1.04 s | 1.49 s | 0.010 ms | 3.9 ms | 8.2 ms | 0.021 ms | 4.0 ms | 7.9 ms |
| restore, all names | 2.02 s | 5.64 s | 0.015 ms | 3.1 ms | 13.6 ms | 0.024 ms | 3.8 ms | 15.7 ms |
| removal, all names | 1.84 s | 4.12 s | 0.012 ms | 2.5 ms | 12.0 ms | 0.021 ms | 2.6 ms | 15.5 ms |

## A graph with 1000000 items

1198800 bases, 1698288 inputs. Built in 0 s. 0.06 GB of memory, 61 bytes per item, 28 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.4 us, 2.9 us | | |
| all sources of 1 million items | 1000000 | 102.8 ms | 298.5 ms | 141.3 ms |

## A graph with 10000000 items

11988000 bases, 16982880 inputs. Built in 3 s. 0.60 GB of memory, 60 bytes per item, 27 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.8 us, 4.3 us | | |
| all sources of 1 million items | 1000000 | 84.1 ms | 250.0 ms | 140.2 ms |
| all sources of 5 million items | 5000000 | 630.2 ms | 1488.8 ms | 1069.6 ms |

## A graph with 100000000 items

119880000 bases, 169828800 inputs. Built in 31 s. 4.76 GB of memory, 48 bytes per item, 22 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.9 us, 4.7 us | | |
| all sources of 1 million items | 1000000 | 99.6 ms | 320.2 ms | 196.3 ms |
| all sources of 5 million items | 5000000 | 847.0 ms | 1895.6 ms | 1150.2 ms |
