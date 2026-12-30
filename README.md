# Cinderblock

> [!WARNING]
> **Work in progress.** Version 0.3.0 has no authentication, encryption or replication, and no
> known deployments. File formats and commands will change.

Cinderblock is a database that keeps track of what each item is based on. When something is removed or replaced,
everything that has no basis left becomes void, and nothing else changes. It returns what is affected, explains why, and
answers the same questions for any time in the past.

It runs as a server with its own command line, or as an embedded Rust library without dependencies. The server
speaks the Redis protocol (RESP2), so existing Redis clients for any language can talk to it. Redis itself is not needed.

## Terms

| Term | Meaning |
|---|---|
| **Item** | Anything that is stored. Cinderblock does not interpret it |
| **Source** | An item that was added directly |
| **Basis** | A set of items that another item is based on. An item can have more than one, and any one is enough |
| **Version** | One state of the content of an item. A basis refers to exact versions |
| **Valid**, **void** | An item is valid if it is a source or one of its bases is valid as a whole. Otherwise it is void |
| **Expected** | An item that others are already based on, but that has not been added yet. It is void until then |
| **Removed**, **erased** | A removed item can be restored. An erased one is gone for good, with its name and content |

## Example

```console
$ cargo build --release
$ target/release/cinderblock --dir data
```

In another terminal:

```console
$ target/release/cinderblock cli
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

(The replies to `ADD` are left out here.)

## Commands

| Command | Reply |
|---|---|
| `ADD item [VALUE content] [BASED ON item ...]` | The version, what became void, and what became valid. New content makes a new version, which replaces the last one. A removed item comes back |
| `EXPECT item ...` | How many are new. Creates items that do not exist yet, so that others can already be based on them. They are void until they are added |
| `REMOVE item ... [DRY RUN] [COUNT]` | What became void, or only how many. A dry run changes nothing |
| `RESTORE item ...` | What became valid |
| `ERASE item` | What became void. Removes all versions for good. Key and content can no longer be read, and the next `COMPACT` deletes them from the disk |
| `VALID item [AT time]` | `1` or `0`; nil if there is or was no such item |
| `GET item [AT time]` | The content |
| `WHY item [AT time]` | A chain of bases down to the sources. For a void item: since when, what caused it, and what each basis lacks |
| `CHANGES item [SINCE time]` | What happened to it and when, with causes. At most 1,000 lines, the oldest first |
| `USES item` | What is directly based on it |
| `COMPACT [KEEP duration]` | `OK`. Shortens the log, see [History](#history) |
| `INFO`, `PING` | |

`item` is the current version, or with `AT` the one that was current then. `item@2` is a certain version. Times look like
`2026-12-30`, `2026-12-30T09:15:00Z` (always UTC) or `1798622100250` (milliseconds since 1970).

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

- Every change of validity is recorded with its time, in memory and through the log. Answers about the past are read from these
  records. Nothing is replayed.
- An answer for a time covers everything that was finished in that millisecond. A removal is never seen in part, however large.
- History is about what the database was told, and when. If something is added late, it was not known before.
- `COMPACT` writes a new, shorter log. Without a limit, all history stays. With `KEEP 90d`, or `--keep-history 90d` as the default of
  the server, only the last 90 days do, and versions that were replaced and void before are deleted. Reads go on
  meanwhile, and writes wait. The log is not compacted automatically.

## Correctness

- The algorithm is proved in Lean ([`proofs/`](proofs/Cinderblock/Engine.lean), 68 theorems): after any update, with any loops,
  exactly the right items are valid. The proofs concern the algorithm. The Rust code is tested against it, not verified.
- The Rust engine agrees with the proved program on 12,000 states ([`tests/lean.trace`](tests/lean.trace)), and with the definition on
  random graphs. After each of these updates, all stored counts are checked.
- About 10,000 random states were asked for again later, with the same answers and explanations as at the time, also after a compaction.
- A log that is cut at any byte opens in a state that existed. Changes that were confirmed survive a kill of the server.
- In the benchmark, all answers were equal to those of differential dataflow, which computes them in an unrelated way.
- There is no `unsafe` code.

## Performance

Mean time to remove something and to get the list of all that became void, over the network, first of two runs. In the second run, the machine
was slower: Cinderblock took up to 51% longer, and the others up to 35%. All times, including percentiles, are in
[`bench/RESULTS.md`](bench/RESULTS.md).

| Workload | Items that become void | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|---|
| AI agent memory (simulated) | fewer than 10 | **0.06 ms** | 0.43 ms | 20 ms | 3.0 ms |
|  | 10 to 999 | **0.09 ms** | 4.3 ms | 69 ms | 16 ms |
| Data and ML lineage (simulated) | fewer than 10 | **0.09 ms** | 0.26 ms | 6.6 ms | 0.70 ms |
|  | 10 to 999 | **0.21 ms** | 4.8 ms | 17 ms | 8.0 ms |
|  | 1,000 or more | **1.9 ms** | 88 ms | 119 ms | 112 ms |
| Rust packages (real data) | fewer than 10 | **0.05 ms** | 0.14 ms | 3.1 ms | 0.67 ms |
|  | 10 to 999 | **0.11 ms** | 5.3 ms | 14 ms | 7.4 ms |
|  | 1,000 or more | **3.7 ms** | 300 ms | 329 ms | 337 ms |

| Agent memory, one client | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|
| Is it valid? | 0.047 ms | 0.050 ms | 0.18 ms | 0.10 ms |
| Add an item | **0.056 ms** | 0.11 ms | 6.2 ms | 0.58 ms |
| Memory | **77 MB** | 226 MB | 217 MB | not measured |

Cinderblock records history in these measurements, and the others do not.

**Published algorithms.** The databases above are general, and have no function for this problem. A harder comparison is with algorithms that were
made for it, written for this benchmark in Rust on plain arrays. Mean time per removal in process, first run. Three rows are left out here, and all
are in [`bench/RESULTS.md`](bench/RESULTS.md). Runs that would have taken longer than 30 s were stopped.

| Workload | Items that become void | Cinderblock | Delete/Rederive (1993) | Backward/Forward (2015) | Rounds (after 1996, 2019) |
|---|---|---|---|---|---|
| AI agent memory | fewer than 10 | **1.1 us** | 8.0 ms | 523 us | 7.3 us |
|  | 10 to 999 | **12 us** | 21 ms | 3.6 ms | 104 us |
| Data and ML lineage | 10 to 999 | **38 us** | 44 us | 872 us | 130 us |
|  | 1,000 or more | **669 us** | 903 us | 12 ms | 2.4 ms |
| Rust packages | fewer than 10 | **0.55 us** | 42 us | 28 us | 1.7 us |
|  | 1,000 or more | **1.0 ms** | 1.2 ms | 4.7 ms | 4.0 ms |
| References, full of loops | fewer than 10 | **1.0 us** | 65 ms | 5.1 ms | 5.6 us |
|  | 1,000 or more | **0.66 ms** | 70 ms | 25 ms | 6.6 ms |
| Confirmations, in no order | fewer than 10 | **6.4 us** | 56 ms | 54 ms | 17 us |
|  | 1,000 or more | **3.1 ms** | 60 ms | 76 ms | 11 ms |

- **Where it is not ahead:** Delete/Rederive is about as fast on lineage, where it won the second run by up to 1.6x, and on large removals of packages.
  It restores items up to 1.7x faster than Cinderblock.
- Cinderblock records history here, and the others do not.
- The last two workloads were made to be bad for Cinderblock: many items get another basis on something newer. It then voids more items for a moment
  than it has to, 1.3 to 1.7 for each that stays void.
- We wrote the other algorithms ourselves, and their authors might do better. They get finished bases, while the systems they come from
  derive them from rules. Everything ran in one thread.

**The past.** With 1 million items, `VALID ... AT` and `VALID` both take 0.05 ms, also for an item that has changed 1 million times. `WHY ... AT` takes
0.07 ms for that item.

**All of crates.io.** The graph of all 4.2 million versions of Rust packages on 2026-12-30 has 6 million items, 21 million bases and 54
million inputs. In process, it was built in 7.2 s and takes 1,376 MB, of which 392 MB are history. A dry run of a security advisory took 30 us in the
median. Removing the package `quote`, on which 2.8 million other versions depend, took 0.65 s.

**Compaction and restart.** For 1 million items with 200 bytes each, `COMPACT` took about 3 s, during which no read waited longer than 5 ms. A start
took 1.1 s.

### Method

- The same operations in the same order for all systems, one client, one machine (2 cores, 8 GB). All answers were compared.
- **Redis, FalkorDB and PostgreSQL run the algorithm of Cinderblock**, as a Lua script, as Cypher queries and as PL/pgSQL functions. None of them
  has a function for this. The implementations were written for this benchmark, and better ones may exist. FalkorDB needs several round trips
  for each removal.
- Redis, PostgreSQL and Cinderblock save changes about every second, FalkorDB not at all.
- Differential dataflow answers much more general queries. It ran with one thread and one update at a time, which does not suit it. It
  is made for batches and several threads.
- Neo4j was not tested, as it could not be downloaded in the test environment. Memgraph and TigerGraph were not tested either.
- Two of three workloads are simulated. For the packages, the graph is real, and the removals are partly real (security advisories)
  and partly random. Optional, platform-specific and test dependencies are left out. The comparison uses the versions published
  before 2020 that have not been yanked since.
- Several clients at once were not measured.
- RDFox and other systems that spread one update over many cores were not tested. On large machines, they can be faster for large removals.

To run it, with clones of [`crates.io-index`](https://github.com/rust-lang/crates.io-index) and
[`advisory-db`](https://github.com/rustsec/advisory-db):

```console
$ cd bench/extract
$ cargo run --release -- crates.io-index advisory-db /data crates2020 2020-01-01
$ cargo run --release -- crates.io-index advisory-db /data crates
$ DATA=/data ../run.sh
```

## Limitations

**What it cannot know**

- Cinderblock knows only what it is told. If a basis is not recorded, or a wrong one is, the answers are wrong.
- Any new content voids all that was based on the version before, even if only a typing error was corrected.

**Features**

- One basis cannot be taken away alone, only whole items.
- Several changes cannot be grouped into one, apart from removing several items at once.
- There is no search, and no list of all items.
- No authentication, encryption, replication or sharding.

**Size and speed**

- The graph and the history have to fit in memory, on one server. The history takes 12 bytes for each change of an item, so
  a removal that voids 4 million items adds 48 MB.
- At most about 850 million versions, and 4 billion recorded changes. When it is full, the database refuses changes.
- Compaction needs memory for a second copy of the database, and writes wait for it: about 3 s for 1 million items.
- A start reads the whole log.
- A removal that affects millions of items blocks all other commands for up to about 1.5 seconds.
- Each update runs on one core, however many there are.
- If an old item gets another basis on something newer, later removals can take more steps, see the last two workloads
  under [Performance](#performance).

**Evidence**

- The Rust code is tested, not verified.
- Two of the three workloads are simulated. There is no known use in production.

## License

[Apache License 2.0](LICENSE)
