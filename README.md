# Cinderblock

> [!WARNING]
> **This is work in progress.** Version 0.7.0 has no automatic failover and no sharding. We know of no
> production use. File formats and commands will change.

Cinderblock is a database that records what each item is based on. When you remove or replace an item, each item that has
no basis left becomes void. Nothing else changes. The reply tells you which items became void. Cinderblock also explains
why, and it can answer the same questions for a time in the past.

Cinderblock operates as a server with its own command line. You can also use it as a Rust library. The library uses
`rustls` for encryption and `argon2` for passwords.
The server uses the Redis protocol (RESP2), so Redis clients for all languages can connect to it. You do not need Redis.

## Quick start

1. Build the program. You need Rust and a C compiler:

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
| `BEGIN`, `COMMIT`, `ABORT` | Make many changes at the same time. Refer to [Groups of changes](#groups-of-changes) |
| `AUTH name password` | Log in. Refer to [Users](#users) |
| `PROMOTE` | A follower becomes the leader. Refer to [Replication](#replication) |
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

## Groups of changes

You can make many changes at the same time. For example, you can replace a source and all its results in one step.

```console
> BEGIN
OK
> REMOVE scan-1
QUEUED
> ADD scan-2
QUEUED
> ADD report BASED ON scan-2
QUEUED
> COMMIT
scan-2@1
report@1
  now void: scan-1@1
  now valid: scan-2@1
```

In this example, `report` was based on `scan-1` before. It does not become void, because it has a basis at the end of the group.

- The reply to `COMMIT` has three lists: the version for each `ADD`, the items that became void, and the items that became valid.
- Other clients see all changes of the group, or none. This is also true after a failure of the server process.
- If one change is not possible, the database makes no change of the group.
- A group can contain `ADD`, `EXPECT`, `REMOVE` and `RESTORE`. It can give new content to each item only one time.
- If you send a question between `BEGIN` and `COMMIT`, the answer does not include the group.
- Other clients must wait during `COMMIT`. A group of 10,000 changes needed 8 to 15 ms in process.
- `ABORT` discards the group.

## Large changes

One removal can make millions of items void. During such a change, other clients can continue to read and to change items.

- The server calculates a large change on a separate plan, with all available cores. It does not change the graph during this
  time.
- Then the full change becomes visible in one step. No client can see only a part of it.
- If other changes occur during the calculation, the server corrects the plan for the items that they touched.
- Only one large change can run at a time. A second large change must wait for the first one.

To set the number of cores, use `--threads`.

## Replication

A follower is a server that copies the data of a different server, its leader. Followers answer questions, and can take over from the leader.

```console
$ cinderblock --dir a --listen 10.0.0.1:7500 --confirm 1
$ cinderblock --dir b --listen 10.0.0.2:7500 --confirm 1 --follow 10.0.0.1:7500
```

- A follower refuses all changes, but it permits a dry run.
- Its data can be older than the data of the leader. `INFO` shows the difference in bytes.
- `--confirm 1` tells the leader to wait until one follower has saved a change. Only then does the client get the reply.
- With `--confirm`, you do not lose a change that got a reply, if you do the steps below.
- With `--sync everysec`, a follower confirms a change before the disk has it. A power failure of both servers can then lose the last second.
- If too few followers confirm in 10 seconds, the client gets an error, and the connection ends. The change stays on the leader.
- Without `--confirm`, a failure of the leader can lose the last changes.

To replace a leader that failed:

1. Make sure that the old leader does not operate. There is no automatic check for two leaders.
2. Compare `log_rank` in the `INFO` of all followers. Select the follower with the largest number. If there is more than one, select the one with the
   largest `log_bytes`. Do not use `log_bytes` alone, because `COMPACT` makes the log shorter.
3. Send `PROMOTE` to this follower.
4. Start the other servers again, with the address of the new leader in `--follow`.

- With `--confirm 1`, you must compare all followers. With `--confirm 2`, one follower can be missing, and so on. Otherwise you can lose changes.
- An old leader can have changes that the new leader does not have. If it becomes a follower, it gets a full copy of the new data. It keeps its old
  log in the same directory, as `log.kept-` and a time.
- `PROMOTE` writes a file with the name `promoted` in the directory. While this file is there, the server does not start with `--follow`. Delete the file
  if this server must follow again.
- A kept log can contain data that you erased. Delete it when you do not need it.
- After `COMPACT` on the leader, each follower gets a full copy. With `--confirm`, new changes must wait for that copy.
- A very large removal stops a follower until it is complete. On the leader, other clients can continue.

## Backup

```console
$ cinderblock backup --connect 10.0.0.1:7500 --to /backups/cinderblock
```

- You can make a backup while the server operates. Clients do not have to wait.
- If the directory has a backup already, the command adds only the new data. After a `COMPACT`, it makes a full copy.
- To use a backup, copy the directory and start a server with `--dir`.

## Users

Without `--users`, each client can do everything. To add a user, add a line to a file:

```console
$ cinderblock user ann write >> users
$ cinderblock --users users
$ CINDERBLOCK_PASSWORD=... cinderblock cli --user ann
```

`cinderblock user` reads the password from the keyboard. The file contains only a hash of it (Argon2id).

| Role | Permitted |
|---|---|
| `read` | Questions and dry runs |
| `write` | Also changes, but not `ERASE` |
| `admin` | All commands |
| `follow` | Questions, dry runs, and copies of the data: for followers and backups |

- The server reads the file again when it changes. If you delete a user or change a password, open connections of that user lose their
  permissions after approximately one second.
- A role applies to all items. You cannot give permissions for specified items.
- A follower or a backup gets its name from `--user`, and its password from `CINDERBLOCK_PASSWORD`.

## Encryption

```console
$ cinderblock --tls-cert server.pem --tls-key server.key
$ cinderblock cli --connect db.example.com:7500 --trust ca.pem
```

- With these options, the server accepts only encrypted connections (TLS 1.2 and 1.3).
- `--trust` gives the file with the certificates that you trust. Use it also with `backup` and `--follow`.
- The server reads the certificate again when it changes.
- The data on the disk is not encrypted. Use an encrypted disk.

## Monitoring

`--metrics 127.0.0.1:9100` starts an HTTP server with three pages:

| Page | Contents |
|---|---|
| `/metrics` | Numbers for Prometheus: size, commands, time, logins that failed, and the lag of followers |
| `/health` | `200` if the database answers |
| `/ready` | `200` if the server is ready for questions. A follower is not ready without a leader, or during a full copy |

These pages have no login. Let only your monitoring system connect to this address.

## Correctness

- We proved the algorithm in Lean ([`proofs/`](proofs/Cinderblock/Engine.lean), 135 theorems). After each update, exactly the
  correct items are valid. This is also true if items are based on each other in loops.
- We proved the rule for replication as well. Before a follower continues, the leader compares only one mark in the two logs. If the marks are equal, the log
  of the follower is the beginning of the log of the leader. This is true after all sequences of failures in the model.
  We also proved that the follower with the highest rank, and then the longest log, has all changes that the compared followers confirmed.
- We killed servers at random times in 480 rounds, and removed the ends of some logs. Clients got a reply for 42,532 changes. After
  each failover, all of these changes were there.
- We also proved that the number of cores and the sequence of steps do not change the result. The correction of a plan is exact
  ([`Rounds.lean`](proofs/Cinderblock/Rounds.lean)).
- The proofs are about the algorithm. The Rust code is tested, but it is not proved.
- The Rust engine agrees with the proved program on 12,000 states ([`tests/lean.trace`](tests/lean.trace)). It also agrees with the
  definition on random graphs. After each update, the tests check all stored counts.
- We made approximately 3.5 million random groups of changes on small graphs, and compared each result with the definition.
- For large changes, we made plans on approximately 40,000 small random graphs. Other changes occurred while each plan was made,
  corrected and copied. Each result was correct.
- In another test, five clients used one server at the same time, with large changes and compactions. After that, a second database
  that read the log had the same state.
- If the log ends at an incorrect byte, the database opens in a state that existed before. Confirmed changes stay after a
  failure of the server process.
- In the benchmark, all answers were the same as the answers of differential dataflow, which uses an unrelated method.
- There is no `unsafe` code.

## Performance

We measured on one machine with 2 cores and 8 GB of memory. All tables show the first of two runs. In the second run, the mean times of
Cinderblock over the network were up to 21% longer. All results are in [`bench/RESULTS.md`](bench/RESULTS.md).

### Comparison with other databases

The table shows the mean time to remove something and to receive the list of all items that became void, over the network.

| Workload | Items that become void | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|---|
| AI agent memory (simulated) | fewer than 10 | **0.03 ms** | 0.31 ms | 15 ms | 1.9 ms |
|  | 10 to 999 | **0.06 ms** | 3.6 ms | 52 ms | 11 ms |
| Data and ML lineage (simulated) | fewer than 10 | **0.06 ms** | 0.17 ms | 4.9 ms | 0.55 ms |
|  | 10 to 999 | **0.16 ms** | 3.8 ms | 13 ms | 6.4 ms |
|  | 1,000 or more | **1.7 ms** | 63 ms | 96 ms | 89 ms |
| Rust packages (real data) | fewer than 10 | **0.03 ms** | 0.09 ms | 2.2 ms | 0.47 ms |
|  | 10 to 999 | **0.07 ms** | 3.3 ms | 9.8 ms | 5.7 ms |
|  | 1,000 or more | **3.2 ms** | 223 ms | 230 ms | 239 ms |

| Agent memory, one client | Cinderblock | Redis | FalkorDB | PostgreSQL |
|---|---|---|---|---|
| Is the item valid? | **0.026 ms** | 0.028 ms | 0.102 ms | 0.056 ms |
| Add an item | **0.031 ms** | 0.073 ms | 4.5 ms | 0.33 ms |
| Memory | **65 MB** | 227 MB | 165 MB | not measured |

In the second run, Redis was faster for the question if an item is valid: 0.028 ms, and 0.031 ms for Cinderblock. Cinderblock records
history in these measurements. The other databases do not.

These databases use the algorithm of Cinderblock, because we found no function of their own that solves the problem. A recursive query in PostgreSQL or
FalkorDB can find all items that depend on an item. But it also finds items that have another basis:

| Workload | Items that become void | Items that PostgreSQL finds | Time of its query |
|---|---|---|---|
| AI agent memory | 4 | 52,450 | 259 ms |
| Data and ML lineage | 628 | 1,117 | 4.2 ms |
| Rust packages | 4 | 859 | 3.4 ms |

These are mean values for the first removals of each workload. FalkorDB needed 4.1 ms to 7 s, and it did not complete all queries.

### Many clients

In this test, 90% of the operations ask if an item is valid. The other operations remove or restore an item. The clients and the
databases shared the 2 cores.

| Clients | Cinderblock | Redis | PostgreSQL |
|---|---|---|---|
| 1 | **33,000** operations per second | 15,000 | 3,600 |
| 4 | **159,000** | 23,000 | 3,600 |
| 16 | **179,000** | 25,000 | 3,400 |
| 64 | **162,000** | 21,000 | 2,800 |

With 64 clients, 99% of the changes in Cinderblock needed less than 10 ms. In Redis, this was 32 ms.

### Comparison with published algorithms

We also compared Cinderblock with three algorithms that were made for this problem. We wrote them in Rust, on plain arrays. The table shows
mean times, in process, on one core.

| Workload | Operation | Cinderblock | Delete/Rederive (1993) | Backward/Forward (2015) | Rounds (after 1996, 2019) |
|---|---|---|---|---|---|
| AI agent memory | Is the item valid? | **0.03 us** | 0.05 us | 0.12 us | 0.04 us |
|  | Add | **0.35 us** | 0.61 us | 0.59 us | 0.58 us |
|  | Restore | **0.70 us** | 1.1 us | 1.9 us | 2.7 us |
|  | Remove, fewer than 10 | **0.49 us** | 5.0 ms | 335 us | 4.3 us |
|  | Remove, 10 to 999 | **4.1 us** | 13 ms | 2.4 ms | 61 us |
|  | Load all | 71 ms | 39 ms | **39 ms** | 62 ms |
| Data and ML lineage | Restore | **23 us** | 32 us | 62 us | 70 us |
|  | Remove, fewer than 10 | 0.63 us | **0.57 us** | 4.3 us | 1.4 us |
|  | Remove, 10 to 999 | **9.6 us** | 18 us | 554 us | 70 us |
|  | Remove, 1,000 or more | **165 us** | 355 us | 7.7 ms | 1.4 ms |
|  | Load all | 97 ms | 51 ms | **48 ms** | 96 ms |
| Rust packages | Restore | **24 us** | 25 us | 30 us | 87 us |
|  | Remove, fewer than 10 | **0.31 us** | 37 us | 24 us | 1.2 us |
|  | Remove, 10 to 999 | **3.8 us** | 22 us | 133 us | 27 us |
|  | Remove, 1,000 or more | **352 us** | 924 us | 3.9 ms | 3.0 ms |
|  | Load all | 53 ms | 35 ms | **34 ms** | 68 ms |
| References, full of loops | Restore | 12 us | **11 us** | 17 us | 68 us |
|  | Remove, fewer than 10 | **0.77 us** | 35 ms | 1.9 ms | 2.2 us |
|  | Remove, 1,000 or more | **505 us** | 37 ms | 11 ms | 2.4 ms |
|  | Load all | 105 ms | 44 ms | **42 ms** | 50 ms |
| Confirmations, in no order | Restore | **19 us** | **19 us** | 21 us | 89 us |
|  | Remove, fewer than 10 | **1.9 us** | 31 ms | 27 ms | 6.2 us |
|  | Remove, 10 to 999 | **7.0 us** | 34 ms | 36 ms | 18 us |
|  | Remove, 1,000 or more | **960 us** | 34 ms | 39 ms | 3.5 ms |
|  | Load all | 122 ms | 44 ms | **42 ms** | 53 ms |

"Fewer than 10" and the other limits are the number of items that become void.

- Cinderblock was the fastest in 17 of the 25 rows, and one row was equal. In the second run, it was the fastest in 18 rows.
- For loading, Cinderblock was slower than Delete/Rederive and Backward/Forward on all workloads. They store less for each item, and they do not
  look for equal sets of inputs.
- In the other 20 rows, Cinderblock was not more than 11% slower than the fastest algorithm in each run.
- Delete/Rederive was faster for small removals in lineage, in both runs.
- Cinderblock records history in these measurements. The other algorithms do not.
- The systems took turns. The table uses the shortest time of each operation, because other work on the machine only makes times
  longer. All systems had the same number of turns: 15, or 3 for the last two workloads.
- **Correction:** For version 0.5.0, slow algorithms had fewer turns than Cinderblock, and we stopped them after 30 seconds. That was not a fair
  comparison. For restores of confirmations, it hid that Cinderblock was slower.
- We made the last two workloads to be difficult for Cinderblock. Many items get another basis on something newer. For each item that stays void,
  Cinderblock then makes 1.0 to 1.8 more items void for a moment.
- The authors of these algorithms could possibly write faster versions. We gave the algorithms complete bases. The systems that they
  come from calculate the bases from rules.

### Groups of changes

Differential dataflow is made for many changes at the same time, and for many threads. This table shows the mean time for a group: a half of
the changes are new bases, and the others are removals and restores.

| Workload | Changes in a group | Cinderblock | Differential dataflow, 2 workers | Fastest published algorithm |
|---|---|---|---|---|
| AI agent memory | 10 | **16 us** | 5.1 ms | 159 us |
|  | 1,000 | **0.41 ms** | 54 ms | 3.5 ms |
|  | 10,000 | **8.1 ms** | 236 ms | 28 ms |
| Data and ML lineage | 10 | **8.4 us** | 0.85 ms | 8.9 us |
|  | 1,000 | **0.60 ms** | 15 ms | 1.5 ms |
|  | 10,000 | **11 ms** | 115 ms | 30 ms |
| Rust packages | 10 | **4.5 us** | 1.8 ms | 11 us |
|  | 1,000 | **0.51 ms** | 45 ms | 2.8 ms |
|  | 10,000 | **8.2 ms** | 270 ms | 45 ms |

In the second run, Delete/Rederive was up to 1.3 times faster for groups of 10 and 100 changes in lineage.

### Large changes and other clients

We put all of crates.io into the server: 6 million items and 21 million bases. Then one client removed the package `quote`, and 4 million items
became void. At the same time, a second client read items, and a third client added items.

| Change | Time | Longest read of others | Longest addition of others | Longest wait in version 0.3.0 |
|---|---|---|---|---|
| No change | - | 3 ms | 2 ms | 1.3 ms |
| Dry run | 0.7 s | 6 ms | 8 ms | 1,087 ms |
| Removal | 1.0 s | 8 ms | 8 ms | 670 ms |
| Restore, with a list of all names | 1.6 s | 14 ms | 16 ms | 1,112 ms |
| Removal, with a list of all names | 1.5 s | 13 ms | 16 ms | 1,066 ms |

- These measurements are from version 0.6.0. In a later run on a slower day of the same machine, the longest waits were 24 ms in version 0.7.0 and
  29 ms in version 0.6.0.
- The column "Time" is for a change without other clients. With two other clients on the 2 cores, the changes needed 0.9 to 5.6 seconds.
- The other columns show the longest wait of both runs. For version 0.3.0, there was one run.
- If a client is alone, some large changes need more time than in version 0.3.0. For Rust packages, removals of 1,000 or more
  items needed 1.2 to 1.4 times more time. This is the cost of the plan, which lets other clients continue.

### Replication, users and encryption

With these functions off, we found no difference in speed between version 0.7.0 and version 0.6.0. We compared them in alternating runs, with 1 to 64
clients. This table shows the median times for one client when a function is on, in the first of two runs:

| | `VALID` | `ADD`, `--sync everysec` | `ADD`, `--sync always` |
|---|---|---|---|
| All off | 31 us | 35 us | 117 us |
| Users | 33 us | 35 us | 101 us |
| Encryption | 42 us | 41 us | 113 us |
| One follower with `--confirm 1` | 37 us | 101 us | 192 us |

- A login needed approximately 30 ms. This is intentional: it makes it slow to guess passwords.
- The follower used the same 2 cores and the same disk. We did not measure with a real network between the servers.
- With 1 million items, a new follower had a full copy after 1.1 s. During this time, no read on the leader needed more than 2.2 ms.
- A change was visible on the follower after 0.13 ms (median). A backup of 66 MB needed 0.1 s.

### Size

| Graph | Memory | For each item or basis | Time to build | Removal of 1 million items, on 1 core |
|---|---|---|---|---|
| 1 million items, 1.2 million bases | 0.06 GB | 28 bytes | 0.1 s | 0.06 s |
| 10 million items, 12 million bases | 0.60 GB | 27 bytes | 2 s | 0.07 s |
| 100 million items, 120 million bases | 4.76 GB | 22 bytes | 22 s | 0.06 s |
| All of crates.io, with history | 0.89 GB | 33 bytes | 7 s | not measured |

- The time for a removal depends on what becomes void. It does not depend on the size of the graph.
- These graphs are in process and have no names. In the server, the names and versions of crates.io needed 0.45 GB more.
- The first three graphs are simulated.
- The last column is for a change without a plan. A plan needed 2.2 to 3.9 times that time on 1 core, and 1.4 to 2.0 times on
  2 cores.
- For crates.io, a dry run of a security advisory needed 15 us (median). A dry run for a package needed 1.5 us (median).

### History, compaction and start

- With 1 million items, `VALID` needed 0.03 ms, and `VALID ... AT` needed 0.04 ms. This is also true for an item that changed 1 million times.
  `WHY ... AT` needed 0.07 ms for that item.
- `COMPACT` needed 3 s for 1 million items with 200 bytes each. During this time, no read needed more than 10 ms.
- A start with this data needed 0.8 s.

### Method

- All systems did the same operations in the same sequence, with one client if not specified. We compared all answers.
- **Redis, FalkorDB and PostgreSQL use the algorithm of Cinderblock**, as a Lua script, as Cypher queries and as PL/pgSQL functions. We
  wrote these programs for this benchmark. Better programs can possibly exist. FalkorDB needs more than one request for each removal.
- Redis, PostgreSQL and Cinderblock save changes approximately each second. FalkorDB does not save changes.
- Differential dataflow answers much more general queries.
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
- A group of changes cannot read. There is no transaction that reads an item and then changes other items.
- A group is always one step. If a very large number of items become void, other clients must wait for all of it.
- There is no search function and no list of all items.
- There is no sharding.
- There is no automatic failover. A person or a different program must promote a follower, and make sure that there is only one leader.
- There is no record of which user made a change.
- Version 0.6.0 cannot read a log that version 0.7.0 changed.

**Size and speed**

- The graph and the history must fit into the memory of one server.
- The maximum is approximately 700 million versions. It is less if there are many bases or recorded changes. When the database is
  full, it refuses changes.
- Compaction needs memory for a second copy of the database. Changes must wait for it, for approximately 3 seconds for 1 million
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
