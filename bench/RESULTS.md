# Raw results

Two runs of `run.sh`, one after the other, with version 0.5.0 on 2026-12-30.
The tables with Delete/Rederive, Backward/Forward and Rounds are in process, without a network. For these tables, the systems
took up to 15 turns, and the shortest time of each operation counts. A system with a total of 10 s or more had fewer turns.
"Stopped" means that the time limit of 30 s was reached, and the means are of the operations done until then.

# Run 1

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 23 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.04 us (0.14 us) | 0.37 us (0.80 us) | 0.89 us (7.12 us) | 0.72 us (2.57 us) | 6.77 us (59 us) | 0.1 s | - |
| Differential dataflow, in process | 0.42 us (0.78 us) | 212 us (901 us) | 1005 us (6208 us) | 642 us (2813 us) | 3088 us (18.5 ms) | 0.8 s | - |
| Cinderblock | 32 us (58 us) | 37 us (66 us) | 40 us (87 us) | 37 us (67 us) | 69 us (322 us) | 0.8 s | 68 MB |
| Redis (script) | 29 us (61 us) | 68 us (131 us) | 199 us (1656 us) | 278 us (2874 us) | 3298 us (35.4 ms) | 4.7 s | 227 MB |
| FalkorDB | 96 us (174 us) | 4113 us (6491 us) | 16.4 ms (80.6 ms) | 13.8 ms (88.5 ms) | 48.1 ms (237.5 ms) | 8.7 s | 201 MB |
| PostgreSQL | 55 us (106 us) | 348 us (538 us) | 1298 us (8040 us) | 1822 us (11.6 ms) | 9974 us (93.7 ms) | 0.9 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 31 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 34 us (464 us) | 0.77 us (1.66 us) | 15 us (95 us) | 224 us (598 us) | 0.1 s | - |
| Differential dataflow, in process | 3666 us (28.8 ms) | 269 us (451 us) | 1636 us (6589 us) | 14.5 ms (29.8 ms) | 0.8 s | - |
| Cinderblock | 229 us (2068 us) | 48 us (122 us) | 125 us (413 us) | 1242 us (3182 us) | 1.0 s | 78 MB |
| Redis (script) | 15.3 ms (157.5 ms) | 136 us (397 us) | 3040 us (16.2 ms) | 54.8 ms (150.7 ms) | 6.3 s | 296 MB |
| FalkorDB | 53.3 ms (309.2 ms) | 4421 us (6721 us) | 11.2 ms (30.9 ms) | 86.5 ms (208.1 ms) | 11.6 s | 249 MB |
| PostgreSQL | 43.5 ms (402.3 ms) | 428 us (719 us) | 5556 us (26.8 ms) | 78.4 ms (191.6 ms) | 1.2 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 33 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 25 us (970 us) | 0.47 us (1.90 us) | 6.83 us (58 us) | 470 us (3518 us) | 0.1 s | - |
| Differential dataflow, in process | 3190 us (83.9 ms) | 227 us (692 us) | 1570 us (7374 us) | 48.6 ms (249.0 ms) | 0.7 s | - |
| Cinderblock | 197 us (4322 us) | 36 us (69 us) | 71 us (237 us) | 3402 us (27.3 ms) | 0.9 s | 70 MB |
| Redis (script) | 14.2 ms (526.4 ms) | 86 us (336 us) | 3115 us (20.1 ms) | 200.2 ms (1595.6 ms) | 5.5 s | 303 MB |
| FalkorDB | 36.7 ms (763.7 ms) | 1809 us (6098 us) | 8720 us (54.6 ms) | 207.1 ms (1395.9 ms) | 11.8 s | 311 MB |
| PostgreSQL | 31.4 ms (1041.8 ms) | 394 us (1307 us) | 4547 us (38.3 ms) | 211.0 ms (1372.2 ms) | 1.1 s | - |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 43114 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.03 us (0.04 us) | 0.28 us (0.53 us) | 0.70 us (6.59 us) | 0.54 us (1.96 us) | 5.56 us (57 us) | 0.1 s | - |
| Delete/Rederive | 0.07 us (0.85 us) | 0.74 us (2.33 us) | 1.42 us (13 us) | 4954 us (19.0 ms) | 13.0 ms (23.1 ms) | 0.0 s | - |
| Backward/Forward | 0.09 us (0.32 us) | 0.54 us (1.04 us) | 1.54 us (14 us) | 316 us (2722 us) | 2117 us (10.1 ms) | 0.0 s | - |
| Rounds | 0.04 us (0.07 us) | 0.50 us (1.91 us) | 2.53 us (30 us) | 3.88 us (39 us) | 55 us (576 us) | 0.1 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 587692 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 31 us (366 us) | 0.55 us (1.09 us) | 11 us (54 us) | 196 us (501 us) | 0.1 s | - |
| Delete/Rederive | 32 us (368 us) | 0.56 us (1.07 us) | 18 us (93 us) | 350 us (1002 us) | 0.0 s | - |
| Backward/Forward | 44 us (408 us) | 3.51 us (34 us) | 439 us (2051 us) | 5568 us (11.9 ms) | 0.0 s | - |
| Rounds | 65 us (755 us) | 1.10 us (2.51 us) | 53 us (284 us) | 1106 us (2714 us) | 0.1 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 25465 more for a moment, 2021482 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 22 us (740 us) | 0.25 us (1.15 us) | 4.99 us (37 us) | 385 us (2942 us) | 0.1 s | - |
| Delete/Rederive | 20 us (656 us) | 28 us (1038 us) | 19 us (298 us) | 700 us (5488 us) | 0.0 s | - |
| Backward/Forward | 21 us (674 us) | 18 us (365 us) | 93 us (740 us) | 2772 us (13.4 ms) | 0.0 s | - |
| Rounds | 82 us (2839 us) | 0.95 us (10 us) | 27 us (266 us) | 2795 us (19.0 ms) | 0.1 s | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 317122 more for a moment, 3471567 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 13 us (133 us) | 0.56 us (5.53 us) | 387 us (901 us) | 0.1 s | - |
| Delete/Rederive (stopped) | 11 us (98 us) | 33.0 ms (38.5 ms) | 35.8 ms (38.5 ms) | 0.0 s | - |
| Backward/Forward | 13 us (137 us) | 1735 us (4354 us) | 9009 us (10.9 ms) | 0.0 s | - |
| Rounds | 60 us (668 us) | 1.90 us (33 us) | 2097 us (3111 us) | 0.0 s | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 568180 more for a moment, 9082303 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 30 us (345 us) | 2.51 us (26 us) | 9.28 us (47 us) | 1308 us (2357 us) | 0.2 s | - |
| Delete/Rederive (stopped) | 31 us (362 us) | 48.8 ms (70.0 ms) | 55.2 ms (83.3 ms) | 54.2 ms (82.8 ms) | 0.0 s | - |
| Backward/Forward (stopped) | 33 us (367 us) | 41.7 ms (73.0 ms) | 56.3 ms (77.8 ms) | 59.5 ms (80.4 ms) | 0.1 s | - |
| Rounds | 126 us (1370 us) | 8.22 us (67 us) | 24 us (103 us) | 5093 us (6023 us) | 0.1 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 5.7 s, 854 MB, 149 bytes per item, 32 per item or basis.

Of this, history: 204 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 9.8 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 15.3 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 12.1 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 11.3 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 10.8 ms |
| package quote | 95 | 2759498 | 4002114 | 506.1 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 527.4 ms |
| package syn | 348 | 2740318 | 3975616 | 533.2 ms |
| package serde | 313 | 2362344 | 3392076 | 473.3 ms |
| package itoa | 38 | 2229420 | 3128696 | 428.0 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 482.8 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 399.7 ms |
| package thiserror | 98 | 2018542 | 2928110 | 403.6 ms |

985 of kind advisory: median 20.1 us, p99 67.8 ms, slowest 446.7 ms

177128 of kind package: median 1.4 us, p99 1.2 ms, slowest 862.2 ms

Removing package quote for real: 4002114 void items in 366.7 ms
## Pauses

Loaded with 21490166 commands in 48 s.

```
items:6000268
versions:6000268
valid:5896988
shared_sets:2075909
graph_bytes:682033572
history_bytes:219627608
name_bytes:447177868
log_bytes:1475827730
```

| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |
|---|---|---|---|---|---|---|---|---|
| nothing | 0.00 s | 1.00 s | 0.007 ms | 0.3 ms | 0.5 ms | 0.010 ms | 0.1 ms | 1.2 ms |
| dry run | 0.55 s | 0.97 s | 0.007 ms | 1.6 ms | 7.7 ms | 0.012 ms | 2.9 ms | 7.9 ms |
| removal | 0.74 s | 1.36 s | 0.011 ms | 3.3 ms | 6.1 ms | 0.018 ms | 3.8 ms | 6.1 ms |
| restore, all names | 1.36 s | 3.80 s | 0.008 ms | 0.6 ms | 17.5 ms | 0.017 ms | 1.4 ms | 17.6 ms |
| removal, all names | 1.35 s | 2.65 s | 0.008 ms | 1.6 ms | 10.8 ms | 0.012 ms | 2.1 ms | 10.7 ms |

## A graph with 1000000 items

1198800 bases, 1698288 inputs. Built in 0 s. 0.07 GB of memory, 66 bytes per item, 30 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.3 us, 1.6 us | | |
| all sources of 1 million items | 1000000 | 44.6 ms | 93.2 ms | 57.9 ms |

## A graph with 10000000 items

11988000 bases, 16982880 inputs. Built in 2 s. 0.60 GB of memory, 60 bytes per item, 27 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.5 us, 2.4 us | | |
| all sources of 1 million items | 1000000 | 52.8 ms | 105.5 ms | 66.4 ms |
| all sources of 5 million items | 5000000 | 435.1 ms | 968.6 ms | 540.9 ms |

## A graph with 100000000 items

119880000 bases, 169828800 inputs. Built in 18 s. 4.79 GB of memory, 48 bytes per item, 22 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.7 us, 2.7 us | | |
| all sources of 1 million items | 1000000 | 51.7 ms | 97.4 ms | 60.8 ms |
| all sources of 5 million items | 5000000 | 386.7 ms | 1035.0 ms | 546.5 ms |

# Run 2

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 23 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.03 us (0.06 us) | 0.33 us (0.70 us) | 0.78 us (7.23 us) | 0.65 us (2.32 us) | 6.04 us (66 us) | 0.1 s | - |
| Differential dataflow, in process | 0.41 us (0.76 us) | 210 us (896 us) | 974 us (5704 us) | 625 us (2798 us) | 2973 us (19.0 ms) | 0.7 s | - |
| Cinderblock | 30 us (55 us) | 34 us (61 us) | 36 us (82 us) | 34 us (58 us) | 63 us (315 us) | 0.8 s | 72 MB |
| Redis (script) | 29 us (59 us) | 67 us (128 us) | 186 us (1556 us) | 264 us (2682 us) | 3091 us (34.9 ms) | 4.3 s | 226 MB |
| FalkorDB | 94 us (171 us) | 4036 us (6172 us) | 16.3 ms (80.8 ms) | 13.6 ms (88.5 ms) | 47.6 ms (225.2 ms) | 7.9 s | 197 MB |
| PostgreSQL | 52 us (103 us) | 329 us (508 us) | 1228 us (7559 us) | 1738 us (10.7 ms) | 9400 us (84.4 ms) | 0.9 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 31 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 32 us (411 us) | 0.68 us (1.64 us) | 13 us (85 us) | 199 us (533 us) | 0.1 s | - |
| Differential dataflow, in process | 3271 us (25.5 ms) | 269 us (478 us) | 1462 us (6011 us) | 12.4 ms (27.9 ms) | 0.7 s | - |
| Cinderblock | 201 us (1723 us) | 44 us (90 us) | 100 us (347 us) | 919 us (2375 us) | 0.9 s | 78 MB |
| Redis (script) | 14.2 ms (185.6 ms) | 130 us (333 us) | 2907 us (14.5 ms) | 49.6 ms (143.5 ms) | 5.8 s | 294 MB |
| FalkorDB | 50.6 ms (307.2 ms) | 4277 us (6488 us) | 10.8 ms (29.3 ms) | 81.8 ms (206.0 ms) | 10.7 s | 249 MB |
| PostgreSQL | 42.0 ms (394.8 ms) | 414 us (748 us) | 5429 us (27.1 ms) | 76.2 ms (168.5 ms) | 1.1 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 33 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 24 us (896 us) | 0.33 us (1.46 us) | 5.57 us (46 us) | 409 us (3067 us) | 0.1 s | - |
| Differential dataflow, in process | 3123 us (80.2 ms) | 222 us (666 us) | 1534 us (7022 us) | 47.4 ms (247.1 ms) | 0.7 s | - |
| Cinderblock | 185 us (4225 us) | 36 us (79 us) | 69 us (241 us) | 3275 us (26.3 ms) | 0.9 s | 71 MB |
| Redis (script) | 13.9 ms (503.1 ms) | 83 us (314 us) | 3119 us (19.7 ms) | 197.8 ms (1502.5 ms) | 5.3 s | 284 MB |
| FalkorDB | 35.6 ms (720.1 ms) | 1786 us (6067 us) | 8433 us (51.1 ms) | 197.9 ms (1297.6 ms) | 11.4 s | 289 MB |
| PostgreSQL | 32.2 ms (1059.9 ms) | 395 us (1298 us) | 4482 us (37.4 ms) | 219.9 ms (1408.8 ms) | 1.1 s | - |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 43114 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.03 us (0.04 us) | 0.26 us (0.49 us) | 0.65 us (6.04 us) | 0.43 us (1.43 us) | 4.17 us (37 us) | 0.1 s | - |
| Delete/Rederive | 0.08 us (0.95 us) | 0.84 us (2.73 us) | 1.63 us (15 us) | 4878 us (18.7 ms) | 12.7 ms (22.4 ms) | 0.0 s | - |
| Backward/Forward | 0.10 us (0.32 us) | 0.52 us (1.04 us) | 1.54 us (15 us) | 312 us (2685 us) | 2085 us (10.5 ms) | 0.0 s | - |
| Rounds | 0.04 us (0.07 us) | 0.43 us (1.75 us) | 2.48 us (29 us) | 3.35 us (34 us) | 48 us (513 us) | 0.1 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 587692 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 30 us (361 us) | 0.54 us (1.12 us) | 11 us (52 us) | 191 us (531 us) | 0.1 s | - |
| Delete/Rederive | 31 us (371 us) | 0.55 us (1.06 us) | 17 us (93 us) | 347 us (999 us) | 0.0 s | - |
| Backward/Forward | 43 us (399 us) | 3.52 us (35 us) | 435 us (2027 us) | 5517 us (11.7 ms) | 0.0 s | - |
| Rounds | 64 us (773 us) | 1.09 us (2.55 us) | 52 us (282 us) | 1092 us (2757 us) | 0.1 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 25465 more for a moment, 2021482 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 21 us (697 us) | 0.23 us (0.90 us) | 4.60 us (32 us) | 372 us (2772 us) | 0.1 s | - |
| Delete/Rederive | 19 us (624 us) | 27 us (945 us) | 18 us (287 us) | 664 us (5035 us) | 0.0 s | - |
| Backward/Forward | 20 us (645 us) | 17 us (352 us) | 89 us (703 us) | 2615 us (12.3 ms) | 0.0 s | - |
| Rounds | 78 us (2671 us) | 0.89 us (9.39 us) | 25 us (252 us) | 2656 us (18.3 ms) | 0.1 s | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 317122 more for a moment, 3471567 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 14 us (130 us) | 0.54 us (5.20 us) | 372 us (822 us) | 0.1 s | - |
| Delete/Rederive (stopped) | 12 us (136 us) | 33.3 ms (38.0 ms) | 36.2 ms (38.1 ms) | 0.0 s | - |
| Backward/Forward | 12 us (122 us) | 1706 us (4212 us) | 8270 us (9830 us) | 0.0 s | - |
| Rounds | 58 us (642 us) | 1.81 us (30 us) | 2016 us (2806 us) | 0.0 s | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 568180 more for a moment, 9082303 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 27 us (315 us) | 2.34 us (24 us) | 8.95 us (61 us) | 1219 us (2664 us) | 0.2 s | - |
| Delete/Rederive (stopped) | 23 us (276 us) | 37.7 ms (58.6 ms) | 42.7 ms (62.2 ms) | 41.5 ms (61.6 ms) | 0.0 s | - |
| Backward/Forward (stopped) | 24 us (301 us) | 29.4 ms (47.9 ms) | 37.2 ms (51.5 ms) | 41.4 ms (59.3 ms) | 0.0 s | - |
| Rounds | 163 us (1786 us) | 10 us (77 us) | 29 us (126 us) | 6580 us (7889 us) | 0.1 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 5.7 s, 854 MB, 149 bytes per item, 32 per item or basis.

Of this, history: 204 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 12.8 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 16.2 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 14.3 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 13.3 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 13.0 ms |
| package quote | 95 | 2759498 | 4002114 | 543.9 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 554.8 ms |
| package syn | 348 | 2740318 | 3975616 | 497.3 ms |
| package serde | 313 | 2362344 | 3392076 | 438.8 ms |
| package itoa | 38 | 2229420 | 3128696 | 415.5 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 442.1 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 409.9 ms |
| package thiserror | 98 | 2018542 | 2928110 | 398.1 ms |

985 of kind advisory: median 17.7 us, p99 73.4 ms, slowest 436.8 ms

177128 of kind package: median 1.4 us, p99 1.2 ms, slowest 802.8 ms

Removing package quote for real: 4002114 void items in 353.1 ms
## Pauses

Loaded with 21490166 commands in 48 s.

```
items:6000268
versions:6000268
valid:5896988
shared_sets:2075909
graph_bytes:682033572
history_bytes:219435392
name_bytes:447177868
log_bytes:1475827730
```

| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |
|---|---|---|---|---|---|---|---|---|
| nothing | 0.00 s | 1.00 s | 0.011 ms | 0.3 ms | 1.0 ms | 0.012 ms | 0.2 ms | 1.1 ms |
| dry run | 0.55 s | 1.33 s | 0.009 ms | 0.3 ms | 8.1 ms | 0.013 ms | 0.4 ms | 7.9 ms |
| removal | 0.74 s | 2.02 s | 0.011 ms | 0.7 ms | 5.2 ms | 0.020 ms | 1.0 ms | 5.2 ms |
| restore, all names | 1.38 s | 3.18 s | 0.007 ms | 0.6 ms | 16.2 ms | 0.017 ms | 2.2 ms | 16.2 ms |
| removal, all names | 1.27 s | 2.36 s | 0.007 ms | 2.1 ms | 10.2 ms | 0.012 ms | 2.9 ms | 10.2 ms |

## A graph with 1000000 items

1198800 bases, 1698288 inputs. Built in 0 s. 0.07 GB of memory, 66 bytes per item, 30 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.3 us, 1.6 us | | |
| all sources of 1 million items | 1000000 | 49.4 ms | 115.8 ms | 66.6 ms |

## A graph with 10000000 items

11988000 bases, 16982880 inputs. Built in 2 s. 0.60 GB of memory, 60 bytes per item, 27 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.6 us, 3.4 us | | |
| all sources of 1 million items | 1000000 | 52.3 ms | 96.4 ms | 58.5 ms |
| all sources of 5 million items | 5000000 | 390.9 ms | 981.4 ms | 576.8 ms |

## A graph with 100000000 items

119880000 bases, 169828800 inputs. Built in 22 s. 4.79 GB of memory, 48 bytes per item, 22 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.9 us, 4.2 us | | |
| all sources of 1 million items | 1000000 | 96.6 ms | 233.7 ms | 98.9 ms |
| all sources of 5 million items | 5000000 | 481.5 ms | 1140.7 ms | 637.6 ms |
