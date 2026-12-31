# Raw results

Two runs of `run.sh`, one after the other, with version 0.4.0 on 2026-12-30.
The tables with Delete/Rederive, Backward/Forward and Rounds are in process, without a network.
"Stopped" means that the time limit of 30 s was reached, and the means are of the operations done until then.

# Run 1

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 25 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.11 us (0.37 us) | 0.42 us (0.91 us) | 1.23 us (9.79 us) | 1.06 us (3.74 us) | 11 us (97 us) | 0.1 s | - |
| Differential dataflow, in process | 0.45 us (0.82 us) | 212 us (927 us) | 1013 us (6525 us) | 649 us (2960 us) | 3155 us (17.2 ms) | 0.8 s | - |
| Cinderblock | 31 us (58 us) | 36 us (63 us) | 39 us (84 us) | 36 us (63 us) | 66 us (323 us) | 0.8 s | 74 MB |
| Redis (script) | 28 us (62 us) | 69 us (143 us) | 207 us (1692 us) | 287 us (2999 us) | 3441 us (38.9 ms) | 4.7 s | 226 MB |
| FalkorDB | 99 us (193 us) | 4329 us (7473 us) | 17.1 ms (87.1 ms) | 14.5 ms (95.3 ms) | 51.0 ms (246.7 ms) | 8.7 s | 208 MB |
| PostgreSQL | 55 us (111 us) | 296 us (496 us) | 1155 us (7407 us) | 1787 us (11.5 ms) | 10.2 ms (91.5 ms) | 0.9 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 36 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 55 us (656 us) | 1.27 us (2.54 us) | 26 us (158 us) | 422 us (1165 us) | 0.2 s | - |
| Differential dataflow, in process | 4051 us (30.5 ms) | 285 us (565 us) | 1815 us (7618 us) | 15.9 ms (31.5 ms) | 0.8 s | - |
| Cinderblock | 281 us (2673 us) | 49 us (94 us) | 153 us (580 us) | 1627 us (4065 us) | 1.2 s | 84 MB |
| Redis (script) | 16.0 ms (177.1 ms) | 187 us (695 us) | 3271 us (19.1 ms) | 56.6 ms (158.8 ms) | 6.7 s | 296 MB |
| FalkorDB | 57.3 ms (356.3 ms) | 4735 us (7214 us) | 12.2 ms (32.7 ms) | 94.2 ms (245.9 ms) | 12.2 s | 245 MB |
| PostgreSQL | 50.2 ms (448.5 ms) | 520 us (975 us) | 6445 us (30.7 ms) | 89.4 ms (218.6 ms) | 1.4 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 39 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 37 us (1125 us) | 0.76 us (4.82 us) | 9.77 us (91 us) | 970 us (7346 us) | 0.1 s | - |
| Differential dataflow, in process | 3230 us (86.8 ms) | 235 us (710 us) | 1632 us (7536 us) | 49.4 ms (246.2 ms) | 0.7 s | - |
| Cinderblock | 199 us (4671 us) | 32 us (77 us) | 73 us (299 us) | 3544 us (27.2 ms) | 0.9 s | 76 MB |
| Redis (script) | 15.0 ms (542.4 ms) | 87 us (336 us) | 3428 us (20.7 ms) | 217.6 ms (1702.3 ms) | 5.6 s | 297 MB |
| FalkorDB | 40.7 ms (906.0 ms) | 1948 us (6903 us) | 9510 us (57.1 ms) | 230.0 ms (1487.9 ms) | 12.4 s | 300 MB |
| PostgreSQL | 34.1 ms (1158.2 ms) | 450 us (1368 us) | 4843 us (40.6 ms) | 235.6 ms (1556.4 ms) | 1.4 s | - |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 43198 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.14 us (0.41 us) | 0.45 us (0.94 us) | 1.44 us (12 us) | 1.16 us (4.06 us) | 10 us (93 us) | 0.1 s | - |
| Delete/Rederive | 0.10 us (1.87 us) | 0.94 us (4.07 us) | 1.54 us (13 us) | 5588 us (22.8 ms) | 14.7 ms (26.9 ms) | 0.0 s | - |
| Backward/Forward | 0.22 us (0.60 us) | 0.87 us (1.62 us) | 2.70 us (29 us) | 378 us (3275 us) | 2668 us (14.7 ms) | 0.0 s | - |
| Rounds | 0.08 us (0.34 us) | 0.91 us (3.96 us) | 4.32 us (63 us) | 6.35 us (62 us) | 87 us (1028 us) | 0.1 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 587692 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 55 us (708 us) | 1.23 us (2.44 us) | 26 us (150 us) | 423 us (1414 us) | 0.2 s | - |
| Delete/Rederive | 37 us (423 us) | 0.73 us (1.55 us) | 20 us (114 us) | 407 us (1097 us) | 0.1 s | - |
| Backward/Forward | 77 us (812 us) | 5.18 us (40 us) | 638 us (3092 us) | 8837 us (21.5 ms) | 0.1 s | - |
| Rounds | 87 us (1006 us) | 1.96 us (5.40 us) | 91 us (559 us) | 1615 us (3533 us) | 0.1 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 25002 more for a moment, 2170186 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 40 us (1225 us) | 0.68 us (2.65 us) | 11 us (95 us) | 987 us (7425 us) | 0.1 s | - |
| Delete/Rederive | 22 us (718 us) | 32 us (1155 us) | 21 us (316 us) | 799 us (6443 us) | 0.0 s | - |
| Backward/Forward | 25 us (767 us) | 21 us (418 us) | 110 us (824 us) | 3314 us (16.0 ms) | 0.0 s | - |
| Rounds | 132 us (4246 us) | 1.47 us (13 us) | 37 us (380 us) | 4767 us (43.9 ms) | 0.1 s | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 318107 more for a moment, 3555340 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 24 us (282 us) | 1.58 us (12 us) | 862 us (2130 us) | 0.2 s | - |
| Delete/Rederive (stopped) | 13 us (138 us) | 35.3 ms (40.9 ms) | 38.6 ms (73.0 ms) | 0.1 s | - |
| Backward/Forward | 20 us (232 us) | 2045 us (5554 us) | 12.6 ms (15.0 ms) | 0.0 s | - |
| Rounds | 69 us (768 us) | 2.42 us (44 us) | 2421 us (3560 us) | 0.1 s | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 571386 more for a moment, 9905053 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 36 us (414 us) | 4.12 us (49 us) | 14 us (79 us) | 1825 us (3551 us) | 0.2 s | - |
| Delete/Rederive (stopped) | 22 us (227 us) | 32.1 ms (37.2 ms) | 35.7 ms (37.3 ms) | 35.4 ms (37.9 ms) | 0.0 s | - |
| Backward/Forward (stopped) | 24 us (267 us) | 33.3 ms (64.3 ms) | 43.7 ms (62.0 ms) | 47.3 ms (83.7 ms) | 0.0 s | - |
| Rounds | 99 us (1069 us) | 7.90 us (65 us) | 23 us (91 us) | 4288 us (5311 us) | 0.1 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 8.1 s, 908 MB, 158 bytes per item, 34 per item or basis.

Of this, history: 246 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 32.4 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 34.3 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 32.9 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 33.5 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 33.1 ms |
| package quote | 95 | 2759498 | 4002114 | 616.0 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 604.1 ms |
| package syn | 348 | 2740318 | 3975616 | 610.5 ms |
| package serde | 313 | 2362344 | 3392076 | 575.1 ms |
| package itoa | 38 | 2229420 | 3128696 | 457.0 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 547.2 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 466.5 ms |
| package thiserror | 98 | 2018542 | 2928110 | 462.6 ms |

985 of kind advisory: median 18.9 us, p99 80.7 ms, slowest 486.6 ms

177128 of kind package: median 1.5 us, p99 1.2 ms, slowest 1008.2 ms

Removing package quote for real: 4002114 void items in 702.6 ms
## Pauses

Loaded with 21490166 commands in 52 s.

```
items:6000268
versions:6000268
valid:5896988
shared_sets:2075909
graph_bytes:694402036
history_bytes:266093672
name_bytes:447177868
log_bytes:1475827730
```

| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |
|---|---|---|---|---|---|---|---|---|
| nothing | 0.00 s | 1.00 s | 0.011 ms | 0.1 ms | 1.3 ms | 0.012 ms | 0.1 ms | 0.7 ms |
| dry run | 0.67 s | 1.96 s | 0.014 ms | 0.4 ms | 7.5 ms | 0.020 ms | 0.5 ms | 7.6 ms |
| removal | 0.98 s | 2.38 s | 0.021 ms | 1.5 ms | 8.9 ms | 0.029 ms | 2.5 ms | 8.1 ms |
| restore, all names | 1.67 s | 6.75 s | 0.013 ms | 0.9 ms | 14.9 ms | 0.034 ms | 1.6 ms | 18.2 ms |
| removal, all names | 1.54 s | 1.87 s | 0.008 ms | 3.6 ms | 16.3 ms | 0.012 ms | 4.0 ms | 20.0 ms |

## A graph with 1000000 items

1198800 bases, 1698288 inputs. Built in 0 s. 0.08 GB of memory, 82 bytes per item, 37 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.4 us, 2.7 us | | |
| all sources of 1 million items | 1000000 | 112.3 ms | 211.6 ms | 116.7 ms |

## A graph with 10000000 items

11988000 bases, 16982880 inputs. Built in 2 s. 0.57 GB of memory, 57 bytes per item, 26 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.8 us, 5.1 us | | |
| all sources of 1 million items | 1000000 | 136.1 ms | 238.0 ms | 132.9 ms |
| all sources of 5 million items | 5000000 | 830.0 ms | 1583.9 ms | 829.5 ms |

## A graph with 100000000 items

119880000 bases, 169828800 inputs. Built in 22 s. 4.81 GB of memory, 48 bytes per item, 22 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.9 us, 3.8 us | | |
| all sources of 1 million items | 1000000 | 128.8 ms | 235.3 ms | 129.4 ms |
| all sources of 5 million items | 5000000 | 821.3 ms | 1283.0 ms | 778.1 ms |

# Run 2

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Graph of Cinderblock: 25 MB, 195146 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.15 us (0.42 us) | 0.48 us (1.03 us) | 1.67 us (13 us) | 1.29 us (4.77 us) | 12 us (102 us) | 0.1 s | - |
| Differential dataflow, in process | 0.47 us (0.88 us) | 217 us (960 us) | 1072 us (8030 us) | 678 us (3117 us) | 3338 us (18.9 ms) | 0.8 s | - |
| Cinderblock | 31 us (63 us) | 38 us (76 us) | 42 us (113 us) | 37 us (76 us) | 80 us (578 us) | 1.0 s | 74 MB |
| Redis (script) | 26 us (60 us) | 67 us (137 us) | 210 us (1806 us) | 286 us (3196 us) | 3666 us (38.9 ms) | 5.0 s | 226 MB |
| FalkorDB | 96 us (187 us) | 4296 us (6759 us) | 17.0 ms (82.3 ms) | 14.4 ms (92.0 ms) | 50.7 ms (250.8 ms) | 9.0 s | 192 MB |
| PostgreSQL | 57 us (116 us) | 387 us (594 us) | 1397 us (8524 us) | 1941 us (12.1 ms) | 10.9 ms (96.8 ms) | 0.9 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Graph of Cinderblock: 36 MB, 258087 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 58 us (778 us) | 1.10 us (2.46 us) | 26 us (209 us) | 510 us (2948 us) | 0.2 s | - |
| Differential dataflow, in process | 4320 us (32.5 ms) | 299 us (618 us) | 1946 us (8161 us) | 16.8 ms (33.1 ms) | 0.8 s | - |
| Cinderblock | 307 us (2854 us) | 53 us (139 us) | 157 us (587 us) | 1719 us (4339 us) | 1.2 s | 84 MB |
| Redis (script) | 15.9 ms (170.5 ms) | 180 us (614 us) | 3260 us (19.8 ms) | 56.1 ms (161.8 ms) | 6.7 s | 293 MB |
| FalkorDB | 58.3 ms (369.1 ms) | 4546 us (7030 us) | 12.1 ms (34.3 ms) | 96.1 ms (267.0 ms) | 12.1 s | 248 MB |
| PostgreSQL | 47.7 ms (438.3 ms) | 527 us (3154 us) | 6048 us (30.0 ms) | 85.5 ms (191.4 ms) | 1.2 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Graph of Cinderblock: 39 MB, 62051 sets of inputs

All 6 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 36 us (1092 us) | 0.68 us (3.62 us) | 9.75 us (97 us) | 942 us (7097 us) | 0.1 s | - |
| Differential dataflow, in process | 3196 us (84.3 ms) | 225 us (698 us) | 1563 us (7306 us) | 48.6 ms (248.3 ms) | 0.7 s | - |
| Cinderblock | 206 us (4813 us) | 34 us (75 us) | 70 us (242 us) | 3575 us (25.2 ms) | 0.9 s | 76 MB |
| Redis (script) | 14.5 ms (517.8 ms) | 81 us (326 us) | 3234 us (21.1 ms) | 208.4 ms (1655.0 ms) | 5.4 s | 306 MB |
| FalkorDB | 40.1 ms (891.7 ms) | 1979 us (6535 us) | 9358 us (57.7 ms) | 228.7 ms (1513.1 ms) | 12.4 s | 281 MB |
| PostgreSQL | 34.1 ms (1151.7 ms) | 428 us (1350 us) | 4825 us (39.9 ms) | 233.8 ms (1509.8 ms) | 1.2 s | - |

## AI agent memory

300000 items, 372209 bases, 631290 inputs, 50000 operations.

Removals: 12114 items void, 104 more for a moment, 43198 steps.

All 4 gave the same answers.

| Mean time (p99) | Valid?, 35059x | Add, 12451x | Restore, 501x | Remove, <10, 1752x | Remove, 10-999, 237x | Load | Memory |
|---|---|---|---|---|---|---|---|
| Cinderblock, in process | 0.14 us (0.40 us) | 0.45 us (0.96 us) | 1.61 us (16 us) | 1.15 us (4.15 us) | 11 us (97 us) | 0.1 s | - |
| Delete/Rederive | 0.10 us (1.89 us) | 0.92 us (4.46 us) | 2.00 us (17 us) | 7846 us (30.6 ms) | 20.4 ms (36.4 ms) | 0.0 s | - |
| Backward/Forward | 0.21 us (0.78 us) | 0.87 us (1.72 us) | 2.52 us (24 us) | 472 us (3989 us) | 3108 us (15.5 ms) | 0.1 s | - |
| Rounds | 0.08 us (0.27 us) | 0.85 us (3.38 us) | 4.05 us (55 us) | 5.96 us (56 us) | 82 us (774 us) | 0.1 s | - |

## Data and ML lineage

352500 items, 427439 bases, 813306 inputs, 600 operations.

Removals: 188431 items void, 0 more for a moment, 587692 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 300x | Remove, <10, 43x | Remove, 10-999, 205x | Remove, 1000+, 52x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 58 us (775 us) | 1.23 us (2.92 us) | 24 us (135 us) | 369 us (991 us) | 0.2 s | - |
| Delete/Rederive | 49 us (644 us) | 0.97 us (2.29 us) | 28 us (141 us) | 551 us (1472 us) | 0.1 s | - |
| Backward/Forward | 76 us (820 us) | 8.53 us (96 us) | 700 us (3255 us) | 8897 us (19.1 ms) | 0.1 s | - |
| Rounds | 101 us (1181 us) | 1.93 us (4.49 us) | 93 us (532 us) | 1755 us (3907 us) | 0.1 s | - |

## Rust packages (real)

237536 items, 400498 bases, 1013385 inputs, 2332 operations.

Removals: 709038 items void, 25002 more for a moment, 2170186 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 1166x | Remove, <10, 750x | Remove, 10-999, 354x | Remove, 1000+, 62x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 41 us (1349 us) | 0.58 us (2.80 us) | 9.87 us (91 us) | 961 us (7091 us) | 0.1 s | - |
| Delete/Rederive | 27 us (906 us) | 38 us (1397 us) | 24 us (388 us) | 942 us (7408 us) | 0.0 s | - |
| Backward/Forward | 30 us (942 us) | 26 us (530 us) | 138 us (1042 us) | 3906 us (19.1 ms) | 0.0 s | - |
| Rounds | 96 us (3348 us) | 1.63 us (26 us) | 32 us (330 us) | 3306 us (21.9 ms) | 0.1 s | - |

## References (full of loops)

200000 items, 597933 bases, 596933 inputs, 4000 operations.

Removals: 230460 items void, 318107 more for a moment, 3555340 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1800x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|
| Cinderblock, in process | 19 us (224 us) | 1.12 us (7.88 us) | 686 us (1760 us) | 0.1 s | - |
| Delete/Rederive (stopped) | 18 us (185 us) | 54.4 ms (60.9 ms) | 58.5 ms (60.6 ms) | 0.1 s | - |
| Backward/Forward | 26 us (305 us) | 3003 us (7499 us) | 15.3 ms (18.3 ms) | 0.1 s | - |
| Rounds | 117 us (1301 us) | 3.37 us (58 us) | 3837 us (5379 us) | 0.1 s | - |

## Confirmations (in no order)

200000 items, 440039 bases, 800166 inputs, 4000 operations.

Removals: 277566 items void, 571386 more for a moment, 9905053 steps.

All 4 gave the same answers.

| Mean time (p99) | Restore, 2000x | Remove, <10, 1668x | Remove, 10-999, 132x | Remove, 1000+, 200x | Load | Memory |
|---|---|---|---|---|---|---|
| Cinderblock, in process | 43 us (501 us) | 4.72 us (50 us) | 17 us (91 us) | 2185 us (3881 us) | 0.3 s | - |
| Delete/Rederive (stopped) | 28 us (301 us) | 45.9 ms (57.6 ms) | 50.4 ms (60.6 ms) | 50.8 ms (59.3 ms) | 0.1 s | - |
| Backward/Forward (stopped) | 31 us (334 us) | 41.1 ms (69.9 ms) | 56.6 ms (73.7 ms) | 58.2 ms (74.6 ms) | 0.1 s | - |
| Rounds | 133 us (1457 us) | 10 us (80 us) | 29 us (113 us) | 5850 us (7733 us) | 0.1 s | - |

## All of crates.io today

6000268 items (5896988 valid), 21430163 bases, 53632395 inputs, 2075909 shared sets. Built in 7.9 s, 908 MB, 158 bytes per item, 34 per item or basis.

Of this, history: 246 MB

| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |
|---|---|---|---|---|
| advisory RUSTSEC-2026-0548 | 119 | 93503 | 119325 | 30.9 ms |
| advisory RUSTSEC-2026-0367 | 114 | 93438 | 119218 | 33.8 ms |
| advisory RUSTSEC-2026-0368 | 114 | 93438 | 119218 | 30.1 ms |
| advisory RUSTSEC-2026-0369 | 114 | 93438 | 119218 | 29.9 ms |
| advisory RUSTSEC-2026-0429 | 114 | 93438 | 119218 | 29.1 ms |
| package quote | 95 | 2759498 | 4002114 | 613.3 ms |
| package proc-macro2 | 167 | 2758882 | 4003395 | 611.0 ms |
| package syn | 348 | 2740318 | 3975616 | 632.6 ms |
| package serde | 313 | 2362344 | 3392076 | 575.6 ms |
| package itoa | 38 | 2229420 | 3128696 | 431.9 ms |
| package unicode-ident | 27 | 2167594 | 3187927 | 558.6 ms |
| package thiserror-impl | 97 | 2018640 | 2928315 | 494.1 ms |
| package thiserror | 98 | 2018542 | 2928110 | 468.2 ms |

985 of kind advisory: median 17.0 us, p99 70.4 ms, slowest 446.2 ms

177128 of kind package: median 1.5 us, p99 1.2 ms, slowest 1068.2 ms

Removing package quote for real: 4002114 void items in 820.6 ms
## Pauses

Loaded with 21490166 commands in 50 s.

```
items:6000268
versions:6000268
valid:5896988
shared_sets:2075909
graph_bytes:694402036
history_bytes:265907628
name_bytes:447177868
log_bytes:1475827730
```

| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |
|---|---|---|---|---|---|---|---|---|
| nothing | 0.00 s | 1.00 s | 0.011 ms | 0.8 ms | 1.0 ms | 0.014 ms | 0.1 ms | 1.4 ms |
| dry run | 0.67 s | 1.14 s | 0.008 ms | 2.2 ms | 11.7 ms | 0.019 ms | 3.9 ms | 12.6 ms |
| removal | 0.91 s | 1.54 s | 0.011 ms | 3.6 ms | 8.0 ms | 0.014 ms | 3.8 ms | 8.5 ms |
| restore, all names | 1.74 s | 5.96 s | 0.011 ms | 0.9 ms | 9.0 ms | 0.022 ms | 2.0 ms | 11.7 ms |
| removal, all names | 1.54 s | 2.84 s | 0.008 ms | 2.5 ms | 20.0 ms | 0.020 ms | 3.5 ms | 20.0 ms |

## A graph with 1000000 items

1198800 bases, 1698288 inputs. Built in 0 s. 0.08 GB of memory, 82 bytes per item, 37 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.5 us, 3.6 us | | |
| all sources of 1 million items | 1000000 | 144.3 ms | 232.8 ms | 128.7 ms |

## A graph with 10000000 items

11988000 bases, 16982880 inputs. Built in 2 s. 0.57 GB of memory, 57 bytes per item, 26 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.7 us, 4.0 us | | |
| all sources of 1 million items | 1000000 | 147.6 ms | 230.0 ms | 125.3 ms |
| all sources of 5 million items | 5000000 | 822.0 ms | 1419.9 ms | 836.4 ms |

## A graph with 100000000 items

119880000 bases, 169828800 inputs. Built in 22 s. 4.81 GB of memory, 48 bytes per item, 22 per item or basis.

| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |
|---|---|---|---|---|
| an item (median, p99) | fewer than 10 | 0.9 us, 3.9 us | | |
| all sources of 1 million items | 1000000 | 117.0 ms | 206.3 ms | 116.8 ms |
| all sources of 5 million items | 5000000 | 803.3 ms | 1273.0 ms | 735.7 ms |
