# Cinderblock: design

Work in progress. The proofs, a first engine in Rust and a server exist. For commands and measurements, see the [README](README.md).

Cinderblock is a database that keeps track of what each item is based on. When a source is removed or replaced,
everything that has no basis left becomes void, and nothing else changes.

## Terms

| Term | Meaning |
|---|---|
| **Item** | Anything that is stored. Cinderblock does not interpret it |
| **Source** | An item that was added directly and is not based on anything |
| **Basis** | A set of items that another item is based on. An item can have more than one, and any one is enough |
| **Version** | One state of the content of an item. A basis refers to exact versions |
| **Valid** | A source, or an item with a basis whose items are all valid. Items that are only based on each other are not valid |
| **Void** | An item that was valid and no longer has such a basis |

An item is *removed* by a user, *replaced* by a newer version, and *void* as a consequence. A void item is kept, and becomes
valid again when its basis does.

## Algorithm

Each item stores its *place*: the time at which it first became valid. A basis is *early* if its inputs are valid and have
earlier places than its item. Each item stores the number of its early bases, and each basis the number of its inputs that
are void. ([`Engine.lean`](proofs/Cinderblock/Engine.lean))

1. **Sink.** Follow the uses of what was removed. For each early basis that breaks, lower the count of its item by one. At
   zero, the item becomes void, and its uses are followed in the same way.
2. **Rise.** Check what became void in step 1, and what got a new basis. If all inputs of some basis are valid, the item
   is valid again, and its uses are followed.

Plain counting is wrong if items form a loop, as they keep each other valid (`counting_fails_in_loops`). Places cannot
decrease all the way around a loop, so early bases never form one. This makes counting safe without a search for other
support. Loops need no separate algorithm.

### What is proved

135 theorems in total, without `sorry` or additional axioms. The most important ones:

| Property | Theorem |
|---|---|
| After any update, with any loops, exactly the right items are valid | `update_is_exact`, `Good.exact` |
| It always ends | `sink` and `rise` are total functions in Lean |
| Removal takes one step per item in the request, and one per use of an item that `sink` voids. The size of the database does not matter. The same holds for `rise` | `sink_cost`, `rise_cost` |
| This is at most k steps per basis that breaks, for at most k inputs per basis | `removal_is_near_optimal` |
| If no basis is late, only items that lose their last basis are voided, and `rise` has nothing to do | `no_wasted_work` |
| If each basis is recorded together with its item, no basis is ever late | `order_lasts`, `Ordered.none_late` |
| A removal that is undone leaves no trace. The order of updates does not matter | `history_does_not_matter` |
| For a set of inputs, the latest place is all that has to be stored to know whether a basis is early | `latest_is_enough` |
| Items can become void in any order, on any number of cores, and with outdated news of each other. The same items are valid in the end | `any_order_will_do`, `old_news_is_safe` |
| Working in rounds gives the same result, and handles each item once | `rounds_agree`, `each_once`, `riseRounds_spec` |
| A plan for a graph that has changed since is repaired by looking only at what the changes touched | `repair_is_exact` |
| A plan takes effect at once, although it is copied to the graph later, in any order | `copying_is_invisible` |
| Of what became void, only items with a late basis can have another one | `only_late_bases_return` |
| Counts stay right on the way back as well, so returning items do not have to look at their bases | `count_is_kept_on_return` |
| Items can return one after another in any order. One that gets back an early basis keeps its place | `any_order_returns`, `returns_to_its_place` |
| No basis of a void item holds. So the bases that it gains during an update are all it has, and at a new place all of them are early | `gained_is_all`, `holding_goes_up`, `new_place_counts_all` |
| An item that waits until all its bases hold has no late basis afterwards | `patience_leaves_none_late` |
| Updates only compare places. New numbers in the same order change nothing | `only_order_matters` |
| A group of changes gives the same valid items as the changes one by one, and handles each item once down and once up | `group_is_exact`, `group_visits_once` |
| `WHY` ends at sources and never goes in circles | `why_ends` |
| The stored count stays right with one subtraction per use | `count_is_kept` |
| Forgetting replaced versions and all bases that use them changes no other item, now or later | `forgetting_is_safe` |

The model was also run on 6,000 random updates with loops, each of them undone once. All results were equal to those of a
computation from scratch (`proofs/TestEngine.lean`).

### In what sense it is optimal

- An engine that knows which bases are intact has to change each basis that breaks. If no basis is late, Cinderblock does at
  most k times as much. This lower bound is an argument about what has to be written. It is not a theorem about all
  possible data structures.
- With late bases, `sink` can void items that `rise` then brings back. The cost is still bounded by the uses of these items.
- For arbitrary loops, no algorithm is known to be fast in general, and there are conditional lower bounds (OMv conjecture,
  Henzinger et al., STOC 2015).

## Groups of changes

A group is one update whose lists hold all that its changes remove and add ([`Order.lean`](proofs/Cinderblock/Order.lean)). So an item that loses a
basis and gets another one is never void, and an item that several changes touch is handled once.

- **Putting it together.** The changes are read one after another. New versions are created on the way, without a basis, so that later changes can use
  them. If a change is not possible, these versions are taken away again.
- **All or nothing on disk.** A group is one entry of the log, with one checksum.
- **From 1,000 new bases on**, the sets of inputs are sorted by their hashes. The table of sets is in the order of the hashes, so it is filled from front to
  back, and the same sets are next to each other. Loading took about a third less time with it.
- **A group is not made as a plan.** The numbers of its new versions would have to be known before it takes effect. So others wait for all of it.

## Large changes

An update of up to 100,000 steps changes the graph directly, which takes a few milliseconds at most. A larger one is taken back,
and made as a plan. ([`Rounds.lean`](proofs/Cinderblock/Rounds.lean), [`plan.rs`](src/plan.rs))

1. **Plan.** The plan holds only what differs from the graph. It is made in rounds. In each round, all items whose turn it is are
   shared out between the cores. Each core locks the graph for a few items at a time, so others get their turn.
2. **Snapshot.** The plan reads the graph as it was when it began. Whoever changes the graph meanwhile keeps a copy of
   what it overwrites, until the plan is done.
3. **Repair.** The plan is adapted to what the changes touched. This is repeated until little is left, and the last time happens
   in the same step as 4.
4. **Taking effect.** The plan is attached to the graph. From then on, everyone sees the graph through the plan. This is one step, however
   large the plan is.
5. **Copying.** The plan is copied to the graph in small parts. Whoever wants to change an item copies it first.

Only one plan exists at a time. Compaction waits for it.

Items that become void in the same round have the same time in the history. Items that return to their places share a time as well. Items that need new places get one each: with one place for a whole
round, more bases were late, and 1.7 times as many items were voided in vain on a workload full of loops.

## Replication

A follower has the same log as its leader, byte by byte, up to some place ([`Replication.lean`](proofs/Cinderblock/Replication.lean)). A backup is the same without a server.

- **Marks.** Before a process makes its first change, it writes a mark with a random number of 128 bits. So nobody else writes after the same mark. A follower that
  connects tells its last mark and the length of its log. If the log of the leader has the same last mark before that place, the log of the follower is a beginning of it
  (`one_mark_is_enough`, `follower_is_a_beginning`). The length alone is not enough (`length_is_not_enough`). The check
  counts the marks that *begin* before that place, as a log can end in the middle of a mark of another one (`one_mark_is_enough_in_bytes`, `end_of_a_mark_is_not_enough`).
- **What the model has:** servers start, write, lose any part of the end of their logs, continue, copy and compact, in any order (`reached_good`). It assumes that the numbers
  are new, and that nobody changes bytes.
- **If the marks differ,** the follower gets the full log. It uses its old data until the copy is complete. The first mark of a compacted log lists the marks of the log before. So the leader can
  tell a follower that is only old from one that can have other changes. Only the latter keeps its old log.
- **Changes do not wait for followers** without `--confirm`. The threads that send the log read the file, and never lock the database.
- **Confirmations.** A follower saves the log, and then sends its length on a second connection. What a follower has confirmed is in its log at the same place
  (`confirmed_is_kept`).
- **Who takes over.** Each start, compaction and promotion begins a new rank, which is a number in the mark. The follower with the highest rank, and of these the one with the
  longest log, has all that the compared followers confirmed (`furthest_has_all`). The longest log alone can lack changes, as a compaction makes logs shorter
  (`longest_is_not_enough`). A promotion adds 1,000,000,000 to the rank, so that an old leader that starts again stays behind. The model has one leader at a time.
- **Not done:** the automatic choice of a new leader. That needs an agreement of most servers, as in Raft. Until then, whoever promotes a follower has to stop the old leader.
- **A compaction is not replicated.** The new log would have to be the same on all servers, but the times of large changes can differ by less than a millisecond. So followers get a
  full copy.

## Optimizations

| Optimization | Effect | Evidence |
|---|---|---|
| Count only early bases | No search for other support, and loops are safe | Proved |
| Keep the place of a void item | No late bases after removal and return. Without it, 7% to 47% of the voided items were voided in vain, and it took 3% to 52% more steps | Proved and simulated |
| Store identical sets of inputs once | h items with the same k inputs take k + h entries and steps instead of k · h | `sharing_changes_nothing`. The savings depend on the data |
| Removal and replacement in one update | An item that gets a new basis at once is not reported as void | `update_is_exact` covers mixed updates |
| An item that needs a new place waits until all its bases hold. In a loop, the first one that waits goes first | Fewer late bases. On the Rust packages, 48 items were voided for a moment, not 25,465, and removals took up to 40% less time | Proved and measured. The proofs hold for any order |
| Read what the next 32 items need, before anything is done with them | The processor waits for many places in memory at once. Removals and restores took up to 25% less time where the graph is larger than the cache, and 5% more in one case | The order is free, which is proved. Measured |
| Keep what an update reads of each item in 8 bytes, apart from the rest. A place is a number of 32 bits, and its time is stored elsewhere | Fewer waits for memory. Up to 12% less time | `only_order_matters`, and measured |
| Do not look for another basis if none was late | Most items that become void are done with one visit | Proved and measured |
| Keep counting early bases of void items during an update | Restoring 4 million items took 0.8 s instead of 3.0 s in process | Proved and measured |
| Return an item as soon as it gets back an early basis. Only others wait for a new place | One visit per returning item, and the last one found goes first, so its data is still in the cache | Proved and measured |
| Count what a waiting item gains | Its bases are not looked at again. Restores of packages took about 5% less time | Proved and measured |
| One record of a time for all items that change in the same round | 8 bytes of history per change, not 12. Restores took about 10% less time | Tested and measured |
| A set that is a basis of one item stores that item itself | 12 bytes per set, not 24 | Measured |
| One record for the first bases of an item | One write when its place changes, not one per basis | Tested and measured |
| No records for bases that an item gets in the millisecond in which it becomes valid | Less history. How much depends on the data | Tested |
| Lists grow by a third or a half, not by a factor of two | Less spare room | Measured |
| Graph in memory, content on disk | No disk reads to find out what becomes void | See below |

Rejected:

- **An array of its own for the numbers of void inputs**, **lists next to each other in the order of the items**, and **reading ahead by two steps.** None was
  faster than the noise of the measurement.
- **Going through a new group from its sources.** It took less time to load, but more bases were late, and removals took up to three times as long. The order in
  which a user gives the bases is better.
- **Moving items to a new place when they get a late basis.** With 5% late bases, this saved at most 14% of the steps, not
  including the cost of moving. Not worth the complexity.
- **Storing the sources of each item.** This can take 2ⁿ sets where 4n + 1 bases suffice (`sets_of_sources_explode`).
- **Processing in order with a priority queue.** Counting gives the same result in any order, without the factor log n.

## Simulation of the algorithm

Eight workloads with 25,000 to 95,000 items. Steps count the visits of bases.

| Workload | Steps per void item, no late bases | With 5% late bases | Voided in vain, 5% late |
|---|---|---|---|
| Security advisories | 1.1 | 1.8 | 13% |
| AI agent memory | 3.8 | 4.8 | 9% |
| Data and ML lineage | 1.8 | 2.2 | 8% |
| Access grants | 3.2 | 4.4 | 12% |
| Compliance evidence | 1.5 | 1.7 | 5% |
| Medical evidence | 3.0 | 3.4 | 5% |
| Supplier certificates | 1.6 | 2.1 | 7% |
| Threat intelligence | 2.2 | 2.6 | 7% |

Without late bases, nothing was voided in vain. The graphs are invented and do not replace a test with real data.

## History

Questions about the past are answered from recorded changes ([`History.lean`](proofs/Cinderblock/History.lean)).

- **What is recorded.** The time whenever an item becomes valid or void, or gets another basis. The latest change until a time
  gives the state at that time (`lookup_is_exact`), and no entry can be left out (`no_change_can_be_dropped`).
- **Places are times.** The clock that gives places follows real time (`clock_can_jump`), with room for about 500,000 steps per millisecond.
  A place only changes when an item becomes valid (`places_change_only_on_rise`), so recording it takes no extra entry. With validity and places,
  explanations of the past are exact and end at sources, as those of the present do.
- **Causes are not recorded.** They follow from the order in which items became void (`cause_is_earlier`), and always lead to something that was
  taken away in the same update (`every_loss_has_a_cause`).
- **Items to which only one thing happened need no record.** Their place says when.
- **Structure.** All records are in one array that only grows, 8 bytes each, and point to the one before of the same item. Every 16th has a link
  further back, which makes any time reachable in O(log n) jumps (Myers 1983). An array per item was tried first. Removing many items took about 35% longer with it,
  as each record went to another place in memory.
- **Cost.** In version 0.2, removals took 0 to 15% longer over the network than without history. Without the network, it was 16 to 97%, and mostly less than 65%. Reads took the same time.

## Storage

| Part | Place |
|---|---|
| Ids, bases, uses, places, counts | Memory, in flat arrays with 32-bit numbers instead of pointers |
| Every change of the graph | Log on disk, written before the reply. Compaction replaces it with a snapshot |
| Content of each version | Files on disk that are only appended to, found by position |

Measured: 48 to 155 bytes per item for the graph, or 22 to 33 for each item or basis, and 60 to 75 bytes more for the key and version. With 32-bit numbers, one graph is
limited to about 700 million versions, 4 billion entries and 4 billion records of history. History comes on top.

Small changes and groups run one after another, and reads between them. Places have 32 bits. After 3.2 billion new places, all get new numbers, which takes one pause.
 A small dry run is an update that is undone from a list of changes. A large
one is a plan that never takes effect.

A compaction writes the current state as a new log, reads it back, and only then replaces the old one. Reads go on meanwhile.

### If the graph outgrows memory

[`OnDisk.lean`](proofs/Cinderblock/OnDisk.lean) has an algorithm for graphs without loops that goes through the affected items in
order, and reads each block once. On every disk, it reads at most as many blocks as any correct deterministic algorithm that
keeps nothing in memory, plus one per item in the request (`sweep_is_optimal`). For large removals, it needed 1.3 to 185
times fewer reads than a plain cascade in the simulation. For small ones, there was no difference. It is not planned for the
first version.

## Use cases

| Use case | Item | Based on | Removed or replaced |
|---|---|---|---|
| Security advisories | This deployment is vulnerable | Advisory, package version, image | Advisory withdrawn or corrected |
| Threat intelligence | This address is hostile | Reports from feeds | A feed turns out to be compromised |
| Data and ML lineage | This metric, feature or model is valid | Data sets it was built from | A data set is found to be corrupt |
| AI agent memory | A conclusion of an agent | Documents, tool results, other conclusions | A document is wrong or was injected |
| Access grants | This account may read this table | Grants, group membership | A grant is revoked |
| Compliance evidence | This control is satisfied | Audits, tests, attestations | Evidence expires or is invalid |
| Medical evidence | This recommendation is supported | Trials, meta-analyses | A trial is retracted |
| Supplier certificates | This product is certified | Certificates of parts and suppliers | A certificate is revoked |
| Credit and identity checks | This customer has this limit | Documents, bureau data, ratings | A document was forged |
| Case law and policy | This rule applies | Precedents, statutes, internal policies | A precedent is overruled |
| Right to erasure | This profile or segment exists | Personal data of users | A user withdraws consent |
| Incident analysis | This service is down because of that one | Alerts, dependencies | An alert was false |

The best fits have large removals, several bases per item and a need to explain: threat intelligence, data
and ML lineage, and security advisories. Access grants are the weakest, because their graphs are usually
small.

## Prior art

| Work | Relation |
|---|---|
| Truth maintenance systems (Doyle 1979, de Kleer 1986) | The model: items with several justifications |
| Counting and DRed (Gupta, Mumick, Subrahmanian 1993) | Counting without loops, and voiding too much first with loops |
| Backward/Forward (Motik et al., AAAI 2015), and counting for recursive rules (Motik et al., *Artificial Intelligence* 2019) | The closest relatives, for facts derived by rules. See the comparison below |
| Differential dataflow, DBSP | Incremental results for queries |
| PolyGraph (arXiv 2610.17719) | Sets of sources per item, at most eight |

### Comparison with published algorithms

The three closest algorithms were written for the benchmark ([`published.rs`](bench/src/published.rs)) and run on five workloads, two of them
made to be bad for Cinderblock. Times are in the [README](README.md#performance).

- **Delete/Rederive** voids everything that loses any basis. It is good if most of that stays void, as in lineage, and bad if items have several bases.
- **Backward/Forward** searches for another proof before it voids an item. The search gets long where many items confirm each other.
- **In version 0.6**, Cinderblock is the fastest in 17 or 18 of 25 comparisons. It loses all five for loading, and the others by at most 11%.
- **A mistake in the comparison of version 0.5.** The slow algorithms had fewer turns, and were stopped after 30 seconds, so their means were about other operations.
  With the same turns for all, restores on the last workload were up to 1.6 times slower than those of Delete/Rederive, not equal. They are equal now.
- **Rounds** counts, as Cinderblock does, but by the round of a computation from scratch in which an item appears. These rounds have to be kept exact, so
  removals also change items that stay valid. A place only has to be earlier than the places that depend on it, so it can stay as it is. That is the
  main difference, and its price is late bases.

**A flaw this found.** Up to version 0.2, a set of inputs got the time of its creation as its place, not the latest place of its members. Bases
looked late that were not. All answers were right, but on agent memory 86,129 items were voided for a moment in vain, where it is 104 now, and removals of
10 to 999 items took 14 times as long in process. The model in Lean has no such sets, so the proof did not cover this. There is a theorem for it now, and a
test that nothing is voided in vain if no basis is late.

None of the ingredients is claimed to be new. The contribution is the combination: bases recorded by users, versions,
explanations, and machine-checked proofs of the algorithm.

## Open questions

- **Many cores.** Plans were 1.4 to 2.1 times faster on 2 cores than on 1. Nothing is known about more. Taking a plan over into the graph uses one core.
- **Medium-sized changes** of just more than 100,000 steps are begun twice, once directly and once as a plan.
- **Changes wait for a compaction.** The same method as for plans could avoid this.
- **More than one server.** Uses that cross servers are not designed yet.
- **Late bases in practice.** How frequent they are is a guess until there is real data.
- **Aliases.** Two names for one item are connectivity in an undirected graph (`shared_is_connectivity`), as in Archipelago.
  Not in the first version.
- **The smallest set of sources whose removal makes an item void** is NP-hard to find. It will not be offered as an exact query.

## Language: Rust

- **The proofs can reach the code.** Aeneas translates a subset of safe Rust to Lean, and Microsoft uses it for SymCrypt. The
  update algorithm could be verified against `Engine.lean`. No comparable route from C++ to Lean was found.
- **It suits the design.** Flat arrays with numbers need no `unsafe` code. A server that reads untrusted input benefits most
  from memory safety.
- **Archipelago is in Rust.** Its log, snapshots, replication and protocol can be adapted.

C++ would have advantages in the choice of libraries and in control over memory allocation. Neither matters much for this
design. No difference in speed is expected.

## Plan

1. **Algorithm and proofs in Lean.** Done.
2. **Core in Rust.** Done: it agrees with the Lean model on random updates. A trial with Aeneas, to verify the code itself, is open.
3. **Comparison** with other databases. The condition was that removals are at least 10 times faster than in PostgreSQL and a graph
   database. Met with PostgreSQL and FalkorDB, except for the smallest removals in one of three workloads (7 times faster than PostgreSQL). There, the
   network takes most of the time. A test with a real workload of a user is open.
4. **History, compaction and erasure.** Done.
5. **Large changes without a pause, on many cores.** Done.
6. **Groups of changes.** Done.
7. **Replication, backup, users, encryption and monitoring.** Done.
8. **Next:** a comparison with RDFox on a machine with many cores. Then taking away a single basis, and a way to mark a new version as equivalent. Then automatic failover.
