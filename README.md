# Cinderblock

> [!WARNING]
> **Work in progress.** Version 0.1.0 is a first engine and server. It has no authentication, replication,
> snapshots or known deployments. File formats and commands will change.

Cinderblock is a database that keeps track of what each item is based on. When something is removed or replaced,
everything that has no basis left becomes void, and nothing else changes. It returns what is affected, and explains why.

It runs as a server that speaks the Redis protocol, or as an embedded Rust library without dependencies.

## Terms

| Term | Meaning |
|---|---|
| **Item** | Anything that is stored. Cinderblock does not interpret it |
| **Source** | An item that was added directly |
| **Basis** | A set of items that another item is based on. An item can have more than one, and any one is enough |
| **Version** | One state of the content of an item. A basis refers to exact versions |
| **Valid**, **void** | An item is valid if it is a source or one of its bases is valid as a whole. Otherwise it is void |

## Example

```console
$ cargo build --release
$ target/release/cinderblock --dir data
```

```console
$ redis-cli -p 7500
> ADD scan-report
> ADD vendor-advisory
> ADD server-vulnerable BASED ON scan-report
> ADD server-vulnerable BASED ON vendor-advisory
> ADD patch-ticket BASED ON server-vulnerable
> REMOVE scan-report
1) "scan-report@1"
> REMOVE vendor-advisory
1) "vendor-advisory@1"
2) "server-vulnerable@1"
3) "patch-ticket@1"
> WHY patch-ticket
1) "patch-ticket@1 is void"
2) "a basis of patch-ticket@1 fails: server-vulnerable@1 is void"
```

## Commands

| Command | Reply |
|---|---|
| `ADD item [VALUE content] [BASED ON item ...]` | The version, what became void, and what became valid. New content makes a new version, which replaces the last one. A removed item comes back |
| `EXPECT item ...` | How many are new. Creates items that do not exist yet, so that others can already be based on them. They are void until they are added |
| `REMOVE item ... [DRY RUN] [COUNT]` | What became void, or only how many. A dry run changes nothing |
| `RESTORE item ...` | What became valid |
| `VALID item` | `1` or `0`; nil if there is no such item |
| `GET item` | The content |
| `WHY item` | A chain of bases down to the sources. For a void item, what each basis lacks |
| `USES item` | What is directly based on it |
| `INFO`, `PING` | |

`item` is the current version, and `item@2` a certain one.

## Correctness

- The algorithm is proved in Lean ([`proofs/`](proofs/Cinderblock/Engine.lean), 59 theorems): after any update, with any loops,
  exactly the right items are valid. The proofs concern the algorithm. The Rust code is tested against it, not verified.
- The Rust engine agrees with the proved program on 12,000 states ([`tests/lean.trace`](tests/lean.trace)), and with the definition on
  random graphs. After each of these updates, all stored counts are checked.
- A log that is cut at any byte opens in a state that existed. Changes that were confirmed survive a kill of the server.
- In the benchmark, all answers were equal to those of differential dataflow, which computes them in an unrelated way.
- There is no `unsafe` code.

## Performance

Mean time to remove something and to get the list of all that became void, over the network, first of two runs. The second run
was up to 22% slower for these. All times, including percentiles, are in [`bench/RESULTS.md`](bench/RESULTS.md).

| Workload | Items that become void | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|---|
| AI agent memory (simulated) | fewer than 10 | **0.06 ms** | 0.43 ms | 19.5 ms | 3.0 ms |
| | 10 to 999 | **0.29 ms** | 4.5 ms | 69 ms | 16 ms |
| Data and ML lineage (simulated) | fewer than 10 | **0.11 ms** | 0.24 ms | 6.9 ms | 0.71 ms |
| | 10 to 999 | **0.27 ms** | 4.6 ms | 19 ms | 8.5 ms |
| | 1,000 or more | **2.6 ms** | 81 ms | 143 ms | 119 ms |
| Rust packages (real data) | fewer than 10 | **0.06 ms** | 0.13 ms | 3.0 ms | 0.64 ms |
| | 10 to 999 | **0.13 ms** | 4.8 ms | 14 ms | 7.2 ms |
| | 1,000 or more | **5.1 ms** | 299 ms | 340 ms | 355 ms |

Without the network, Cinderblock takes 1 to 5 us for the smallest and 0.6 to 0.8 ms for the largest removals. Differential dataflow
takes 330 to 950 us and 24 to 78 ms.

| Agent memory, one client | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|
| Is it valid? | 0.047 ms | 0.052 ms | 0.17 ms | 0.10 ms |
| Add an item | **0.055 ms** | 0.12 ms | 6.2 ms | 0.58 ms |
| Memory | **76 MB** | 226 MB | 195 MB | not measured |

**All of crates.io.** The graph of all 4.2 million versions of Rust packages on 2026-12-30 has 6 million items, 21 million bases and 54
million inputs. In process, it was built in 5.2 s and takes 920 MB. A security advisory took 15 us in the median and 20 ms for the 99th percentile.
Removing the package `quote`, on which 2.8 million other versions depend, took 0.66 s.

**Restart.** 1 million items with 200 bytes each: added in 4.9 s, and loaded from the log in 1.4 s.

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

- The graph has to fit in memory: about 160 bytes per item for the packages above, and 60 to 80 bytes more for the key and version. The
  numbers in use allow about 2 billion items and 4 billion entries.
- The log is never compacted, and is read in full at a start.
- A removal that affects millions of items blocks all other commands for up to about a second.
- One basis cannot be taken away alone, only whole items.
- There is no history yet, such as what was valid at a certain time.
- One server only, without replication, authentication or encryption.

## License

[Apache License 2.0](LICENSE)
