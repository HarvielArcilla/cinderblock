# Cinderblock

> [!WARNING]
> **Work in progress.** Version 0.2.0 has no authentication, encryption or replication, and no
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

- The algorithm is proved in Lean ([`proofs/`](proofs/Cinderblock/Engine.lean), 67 theorems): after any update, with any loops,
  exactly the right items are valid. The proofs concern the algorithm. The Rust code is tested against it, not verified.
- The Rust engine agrees with the proved program on 12,000 states ([`tests/lean.trace`](tests/lean.trace)), and with the definition on
  random graphs. After each of these updates, all stored counts are checked.
- About 10,000 random states were asked for again later, with the same answers and explanations as at the time, also after a compaction.
- A log that is cut at any byte opens in a state that existed. Changes that were confirmed survive a kill of the server.
- In the benchmark, all answers were equal to those of differential dataflow, which computes them in an unrelated way.
- There is no `unsafe` code.

## Performance

Mean time to remove something and to get the list of all that became void, over the network, first of two runs. In the second run, the times of
Cinderblock differed by at most 8%. All times, including percentiles, are in [`bench/RESULTS.md`](bench/RESULTS.md).

| Workload | Items that become void | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|---|
| AI agent memory (simulated) | fewer than 10 | **0.07 ms** | 0.46 ms | 20 ms | 2.9 ms |
|  | 10 to 999 | **0.36 ms** | 4.8 ms | 68 ms | 17 ms |
| Data and ML lineage (simulated) | fewer than 10 | **0.09 ms** | 0.27 ms | 7.0 ms | 0.65 ms |
|  | 10 to 999 | **0.29 ms** | 4.9 ms | 18 ms | 8.2 ms |
|  | 1,000 or more | **2.9 ms** | 82 ms | 135 ms | 118 ms |
| Rust packages (real data) | fewer than 10 | **0.07 ms** | 0.14 ms | 3.3 ms | 0.70 ms |
|  | 10 to 999 | **0.17 ms** | 4.9 ms | 15 ms | 7.9 ms |
|  | 1,000 or more | **6.4 ms** | 308 ms | 385 ms | 419 ms |

| Agent memory, one client | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|
| Is it valid? | 0.048 ms | 0.049 ms | 0.17 ms | 0.10 ms |
| Add an item | **0.057 ms** | 0.12 ms | 6.2 ms | 0.50 ms |
| Memory | **84 MB** | 224 MB | 198 MB | not measured |

Cinderblock records history in these measurements, and the others do not. Compared with version 0.1, which had none, this makes removals up to 15%
slower over the network.

**The past.** With 1 million items, `VALID ... AT` and `VALID` both take 0.05 ms, also for an item that has changed 1 million times. `WHY ... AT` takes
0.08 ms for that item.

**All of crates.io.** The graph of all 4.2 million versions of Rust packages on 2026-12-30 has 6 million items, 21 million bases and 54
million inputs. In process, it was built in 7.1 s and takes 1,376 MB, of which 392 MB are history. A dry run of a security advisory took 34 us in the
median. Removing the package `quote`, on which 2.8 million other versions depend, took 0.7 to 0.9 s.

**Compaction and restart.** For 1 million items with 200 bytes each, `COMPACT` took 3.2 s, during which no read waited longer than 6 ms. A start
took 0.9 s.

### Method

- The same operations in the same order for all systems, one client, one machine (2 cores, 8 GB). All answers were compared.
- **Redis, FalkorDB and PostgreSQL run the algorithm of Cinderblock**, as a Lua script, as Cypher queries and as PL/pgSQL functions. None of them
  has a function for this. The implementations were written for this benchmark, and better ones may exist. FalkorDB needs several round trips
  for each removal.
- Redis, PostgreSQL and Cinderblock save changes about every second, FalkorDB not at all.
- Differential dataflow answers much more general queries. It ran with one thread and one update at a time, which does not suit it. It
  is made for batches and several threads.
- Neo4j was not tested, as it could not be downloaded in the test environment. Memgraph, TigerGraph and RDFox were not tested either.
- Two of three workloads are simulated. For the packages, the graph is real, and the removals are partly real (security advisories)
  and partly random. Optional, platform-specific and test dependencies are left out. The comparison uses the versions published
  before 2020 that have not been yanked since.
- Several clients at once were not measured.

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
- A removal that affects millions of items blocks all other commands for up to about a second.
- If an old item gets another basis on something newer, later removals can take more steps.

**Evidence**

- The Rust code is tested, not verified.
- Two of the three workloads are simulated. There is no known use in production.

## License

[Apache License 2.0](LICENSE)
