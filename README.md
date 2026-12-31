# Cinderblock

> [!WARNING]
> **This is work in progress.** Version 0.4.0 has no authentication, no encryption and no replication. We know of no
> production use. File formats and commands will change.

Cinderblock is a database that records what each item is based on. When you remove or replace an item, each item that has
no basis left becomes void. Nothing else changes. The reply tells you which items became void. Cinderblock also explains
why, and it can answer the same questions for a time in the past.

Cinderblock operates as a server with its own command line. You can also use it as a Rust library with no dependencies.
The server uses the Redis protocol (RESP2), so Redis clients for all languages can connect to it. You do not need Redis.

## Quick start

1. Build the program:

   ```console
   $ cargo build --release
   ```

2. Start the server:

   ```console
   $ target/release/cinderblock --dir data
   ```

3. Open a second terminal. Start the command line:

   ```console
   $ target/release/cinderblock cli
   ```

4. Add items, and tell the database what they are based on. Then remove the sources:

   ```console
   > ADD scan-report
   > ADD vendor-advisory
   > ADD server-vulnerable BASED ON scan-report
   > ADD server-vulnerable BASED ON vendor-advisory
   > ADD patch-ticket BASED ON server-vulnerable
   > REMOVE scan-report
   scan-report@1
   > REMOVE vendor-advisory
   vendor-advisory@1
   server-vulnerable@1
   patch-ticket@1
   > WHY patch-ticket
   patch-ticket@1 is void since 2026-12-30T14:20:07.512Z, as vendor-advisory@1 was removed
   a basis of patch-ticket@1 fails: server-vulnerable@1 is void
   ```

This example does not show the replies to `ADD`.

## Terms

| Term | Meaning |
|---|---|
| **Item** | A thing that you store. Cinderblock does not interpret it |
| **Source** | An item that you add directly |
| **Basis** | A set of items that another item is based on. An item can have more than one basis. One is sufficient |
| **Version** | One state of the content of an item. A basis refers to specified versions |
| **Valid**, **void** | A source is valid. An item is also valid if all items of one of its bases are valid. All other items are void |
| **Expected** | An item that other items are based on, but that you did not add yet. It is void until you add it |
| **Removed**, **erased** | You can restore a removed item. You cannot restore an erased item, its name or its content |

## Commands

| Command | Reply |
|---|---|
| `ADD item [VALUE content] [BASED ON item ...]` | The version, the items that became void, and the items that became valid. New content makes a new version, which replaces the last one. If the item was removed, this command restores it |
| `EXPECT item ...` | The number of new items. This command makes items that other items can be based on. They are void until you add them |
| `REMOVE item ... [DRY RUN] [COUNT]` | The items that became void. With `COUNT`, only their number. A dry run changes nothing |
| `RESTORE item ...` | The items that became valid |
| `ERASE item` | The items that became void. This command erases all versions. You cannot read the key or the content after that. The next `COMPACT` deletes them from the disk |
| `VALID item [AT time]` | `1` or `0`. The reply is nil if the item does not exist, or did not exist at that time |
| `GET item [AT time]` | The content |
| `WHY item [AT time]` | For a valid item, a chain of bases down to the sources. For a void item, the time, the cause, and what is missing from each basis |
| `CHANGES item [SINCE time]` | The changes of the item, with their times and causes. The oldest change comes first. The maximum is 1,000 lines |
| `USES item` | The items that are directly based on the item |
| `COMPACT [KEEP duration]` | `OK`. This command makes the log shorter. Refer to [History](#history) |
| `INFO`, `PING` | |

`item` is the current version. With `AT`, it is the version that was current at that time. `item@2` is a specified version.
You can write a time as `2026-12-30`, as `2026-12-30T09:15:00Z` (always UTC), or as `1798622100250` (milliseconds since
1970).

## History

```console
> VALID report AT 2026-03-15
1
> WHY report AT 2026-03-15
report@1 is based on audit@1
audit@1 is a source
> CHANGES report
2026-01-01T09:00:00.000Z report@1 was based on audit@1
2026-01-01T09:00:00.000Z report@1 became valid
2026-05-11T16:30:00.000Z report@1 became void, as audit@1 was replaced
```

- The database records the time of each change of validity. It keeps these records in memory and writes them to the log.
- An answer for a time includes all changes that were completed in that millisecond. You cannot see only a part of a change.
- History tells you what the database knew at that time. If you add an item late, the database did not know it before.
- `COMPACT` writes a new, shorter log. It keeps all history, unless you set a limit.
- `COMPACT KEEP 90d` keeps the history of the last 90 days. It deletes versions that were replaced and void before that.
  `--keep-history 90d` makes this the default for the server.
- During a compaction, you can read, but changes must wait. The server does not start a compaction automatically.

## Large changes

One removal can make millions of items void. During such a change, other clients can continue to read and to change items.

- The server calculates a large change on a separate plan, with all available cores. It does not change the graph during this
  time.
- Then the full change becomes visible in one step. No client can see only a part of it.
- If other changes occur during the calculation, the server corrects the plan for the items that they touched.
- Only one large change can run at a time. A second large change must wait for the first one.

To set the number of cores, use `--threads`.

## Correctness

- We proved the algorithm in Lean ([`proofs/`](proofs/Cinderblock/Engine.lean), 89 theorems). After each update, exactly the
  correct items are valid. This is also true if items are based on each other in loops.
- We also proved that the number of cores and the sequence of steps do not change the result. The correction of a plan is exact
  ([`Rounds.lean`](proofs/Cinderblock/Rounds.lean)).
- The proofs are about the algorithm. The Rust code is tested, but it is not proved.
- The Rust engine agrees with the proved program on 12,000 states ([`tests/lean.trace`](tests/lean.trace)). It also agrees with the
  definition on random graphs. After each update, the tests check all stored counts.
- For large changes, we made approximately 1 million plans on small random graphs. Other changes occurred while each plan was made,
  corrected and copied. Each result was correct.
- In another test, five clients used one server at the same time, with large changes and compactions. After that, a second database
  that read the log had the same state.
- If the log ends at an incorrect byte, the database opens in a state that existed before. Confirmed changes stay after a
  failure of the server process.
- In the benchmark, all answers were the same as the answers of differential dataflow, which uses an unrelated method.
- There is no `unsafe` code.

## Performance

We measured on one machine with 2 cores and 8 GB of memory. All tables show the first of two runs. In the second run, no mean time of
Cinderblock over the network was more than 21% longer. All results are in [`bench/RESULTS.md`](bench/RESULTS.md).

### Comparison with other databases

The table shows the mean time to remove something and to receive the list of all items that became void, over the network.

| Workload | Items that become void | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|---|
| AI agent memory (simulated) | fewer than 10 | **0.04 ms** | 0.29 ms | 15 ms | 1.8 ms |
|  | 10 to 999 | **0.07 ms** | 3.4 ms | 51 ms | 10 ms |
| Data and ML lineage (simulated) | fewer than 10 | **0.05 ms** | 0.19 ms | 4.7 ms | 0.52 ms |
|  | 10 to 999 | **0.15 ms** | 3.3 ms | 12 ms | 6.4 ms |
|  | 1,000 or more | **1.6 ms** | 57 ms | 94 ms | 89 ms |
| Rust packages (real data) | fewer than 10 | **0.03 ms** | 0.09 ms | 1.9 ms | 0.45 ms |
|  | 10 to 999 | **0.07 ms** | 3.4 ms | 9.5 ms | 4.8 ms |
|  | 1,000 or more | **3.5 ms** | 218 ms | 230 ms | 236 ms |

| Agent memory, one client | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|
| Is the item valid? | 0.031 ms | **0.028 ms** | 0.099 ms | 0.055 ms |
| Add an item | **0.036 ms** | 0.069 ms | 4.3 ms | 0.30 ms |
| Memory | **74 MB** | 226 MB | 208 MB | not measured |

Cinderblock records history in these measurements. The other databases do not.

### Comparison with published algorithms

The other databases have no function for this problem. Thus we also compared Cinderblock with three algorithms that were made for it. We
wrote them in Rust, on plain arrays. The table shows the mean time for each removal, in process, on one core.

| Workload | Items that become void | Cinderblock | Delete/Rederive (1993) | Backward/Forward (2015) | Rounds (after 1996, 2019) |
|---|---|---|---|---|---|
| AI agent memory | fewer than 10 | **1.2 us** | 5.6 ms | 378 us | 6.4 us |
|  | 10 to 999 | **10 us** | 15 ms | 2.7 ms | 87 us |
| Data and ML lineage | fewer than 10 | 1.2 us | **0.7 us** | 5.2 us | 2.0 us |
|  | 10 to 999 | 26 us | **20 us** | 638 us | 91 us |
|  | 1,000 or more | 423 us | **407 us** | 8.8 ms | 1.6 ms |
| Rust packages | fewer than 10 | **0.7 us** | 32 us | 21 us | 1.5 us |
|  | 10 to 999 | **11 us** | 21 us | 110 us | 37 us |
|  | 1,000 or more | 1.0 ms | **0.8 ms** | 3.3 ms | 4.8 ms |
| References, full of loops | fewer than 10 | **1.6 us** | 35 ms | 2.0 ms | 2.4 us |
|  | 1,000 or more | **0.9 ms** | 39 ms | 13 ms | 2.4 ms |
| Confirmations, in no order | fewer than 10 | **4.1 us** | 32 ms | 33 ms | 7.9 us |
|  | 10 to 999 | **14 us** | 36 ms | 44 ms | 23 us |
|  | 1,000 or more | **1.8 ms** | 35 ms | 47 ms | 4.3 ms |

- Delete/Rederive is approximately as fast as Cinderblock on lineage and on large removals of packages. Each of them was faster
  in some of the measurements. Delete/Rederive restores items up to 1.8 times faster.
- On the other workloads, Delete/Rederive needs up to 22,000 times more time. Cinderblock is the only one of the four that is fast on all
  five workloads.
- Cinderblock records history in these measurements. The other algorithms do not.
- We made the last two workloads to be difficult for Cinderblock. Many items get another basis on something newer. For each item that stays void,
  Cinderblock then makes 1.4 to 2.1 more items void for a moment.
- The authors of these algorithms could possibly write faster versions. We gave the algorithms complete bases. The systems that they
  come from calculate the bases from rules.
- We stopped a measurement after 30 seconds. This occurred for Delete/Rederive and Backward/Forward on the last two workloads.

### Large changes and other clients

We put all of crates.io into the server: 6 million items and 21 million bases. Then one client removed the package `quote`, and 4 million items
became void. At the same time, a second client read items, and a third client added items.

| Change | Time | Longest read of others | Longest addition of others | Longest wait in version 0.3.0 |
|---|---|---|---|---|
| No change | - | 1.3 ms | 1.4 ms | 1.3 ms |
| Dry run | 0.7 s | 12 ms | 13 ms | 1,087 ms |
| Removal | 1.0 s | 9 ms | 9 ms | 670 ms |
| Restore, with a list of all names | 1.7 s | 15 ms | 18 ms | 1,112 ms |
| Removal, with a list of all names | 1.5 s | 20 ms | 20 ms | 1,066 ms |

- The column "Time" is for a change without other clients. With two other clients on the 2 cores, the changes needed 1.1 to 6.8 seconds.
- The other columns show the longest wait of both runs. For version 0.3.0, there was one run.
- If a client is alone, some large changes need more time than in version 0.3.0. For Rust packages, removals of 1,000 or more
  items needed 1.3 to 1.5 times more time. This is the cost of the plan, which lets other clients continue.

### Size

| Graph | Memory | For each item or basis | Time to build | Removal of 1 million items, on 1 core |
|---|---|---|---|---|
| 1 million items, 1.2 million bases | 0.08 GB | 37 bytes | 0.1 s | 0.11 s |
| 10 million items, 12 million bases | 0.57 GB | 26 bytes | 2 s | 0.14 s |
| 100 million items, 120 million bases | 4.81 GB | 22 bytes | 22 s | 0.13 s |
| All of crates.io, with history | 0.95 GB | 34 bytes | 8 s | not measured |

- The time for a removal depends on what becomes void. It does not depend on the size of the graph.
- These graphs are in process and have no names. In the server, the names and versions of crates.io needed 0.45 GB more.
- The first three graphs are simulated.
- A plan for a large change was 1.6 to 1.9 times faster on 2 cores than on 1 core.
- For crates.io, a dry run of a security advisory needed 19 us (median). A dry run for a package needed 1.5 us (median).

### History, compaction and start

- With 1 million items, `VALID` and `VALID ... AT` need the same time: 0.03 ms. This is also true for an item that changed 1 million times.
  `WHY ... AT` needs 0.05 ms for that item.
- `COMPACT` needed 2 s for 1 million items with 200 bytes each. During this time, no read needed more than 7 ms.
- A start with this data needed 0.7 s.

### Method

- All systems did the same operations in the same sequence, with one client. We compared all answers.
- **Redis, FalkorDB and PostgreSQL use the algorithm of Cinderblock**, as a Lua script, as Cypher queries and as PL/pgSQL functions. We
  wrote these programs for this benchmark. Better programs can possibly exist. FalkorDB needs more than one request for each removal.
- Redis, PostgreSQL and Cinderblock save changes approximately each second. FalkorDB does not save changes.
- Differential dataflow answers much more general queries. We used one thread and one update at a time, which is not its best
  condition. It is made for groups of updates and for many threads.
- We could not download Neo4j in the test environment. We did not test Memgraph and TigerGraph.
- For the packages, the graph is real. Some of the removals are real security advisories, and the others are random. We ignored optional
  dependencies, test dependencies and dependencies for one platform. The comparison uses versions from before 2020.

To run the benchmark:

1. Clone [`crates.io-index`](https://github.com/rust-lang/crates.io-index) and
   [`advisory-db`](https://github.com/rustsec/advisory-db).

2. Extract the data, and start the benchmark:

   ```console
   $ cd bench/extract
   $ cargo run --release -- crates.io-index advisory-db /data crates2020 2020-01-01
   $ cargo run --release -- crates.io-index advisory-db /data crates
   $ DATA=/data ../run.sh
   ```

## Limitations

**What the database cannot know**

- Cinderblock knows only what you tell it. If a basis is missing or incorrect, the answers are incorrect.
- New content always makes all items void that were based on the old version. This is also true for a small correction.

**Functions**

- You cannot remove one basis. You can only remove a full item.
- You cannot put different changes into one transaction. You can remove more than one item at a time.
- There is no search function and no list of all items.
- There is no authentication, no encryption, no replication and no sharding.

**Size and speed**

- The graph and the history must fit into the memory of one server.
- The maximum is approximately 700 million versions. It is less if there are many bases or recorded changes. When the database is
  full, it refuses changes.
- Compaction needs memory for a second copy of the database. Changes must wait for it, for approximately 2 seconds for 1 million
  items.
- At the start, the server reads the full log.
- A large change needs additional memory until it is complete.
- If an old item gets another basis on a newer item, later removals can need more steps. Refer to the last two workloads
  in the table of published algorithms.

**Evidence**

- We tested large changes with a maximum of 2 cores. We do not know how fast they are with more cores.
- We did not compare Cinderblock with RDFox. We think that it is the strongest other system for a related problem. Its
  [authors](https://www.cs.ox.ac.uk/people/boris.motik/pubs/npmhwb15RDFox-scalable.pdf) measured billions of facts, and much higher speed on many cores.
- Two of the three workloads in the comparison are simulated.

## License

[Apache License 2.0](LICENSE)
