//! What is based on what, and what is valid. The algorithm of `proofs/Cinderblock/Engine.lean`.
//!
//! Each item has a place: the time at which it first became valid. A basis is early if
//! its inputs are valid and have earlier places than its item. Items store how many early
//! bases they have. As places cannot decrease all the way around a loop, counting only
//! these is safe with loops.
//!
//! Inputs that several items share are stored once, as a set. A set is like an item
//! whose only basis is its members (Lean: `sharing_changes_nothing`). A basis with a
//! single input needs no set.
//!
//! Updates run in rounds (`proofs/Cinderblock/Rounds.lean`): what becomes void or valid in one
//! round follows from the rounds before. A small update changes the graph at once. One that takes
//! more than [`SMALL`] steps is taken back, and made as a [`Plan`] beside the graph instead.

use crate::events::{Chain, Event, Events, Kind};
use crate::lists::{List, Lists};
use crate::plan::{Plan, Saved};
use crate::table::Table;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;

/// Marks the number of a set, where items and sets are mixed.
pub(crate) const SET: u32 = 1 << 31;

/// Stands for a basis that needs nothing, which makes an item a source.
pub(crate) const SOURCE: u32 = u32::MAX;

/// The most steps of an update that changes the graph directly, in the server. This takes one or two
/// milliseconds.
pub const SMALL: u64 = 100_000;

/// Times have this many bits for what happens within a millisecond.
const SUB: u32 = 19;
/// Milliseconds from 1970 to 2025. Times start there.
const EPOCH: u64 = 1_735_689_600_000;

/// The graph has no room for a change. Nothing has changed then.
#[derive(Debug, PartialEq, Eq)]
pub struct Full;

/// What every step of an update needs of an item. Four fit into a line of the cache.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Item {
    /// When it first became valid, or zero for never.
    pub place: u64,
    /// How many of its bases are early. Being a source counts as one. Zero if it is void, except
    /// while an update brings it back. Lean: `void_counts_are_zero`.
    pub early: u32,
    pub valid: bool,
    pub source: bool,
    /// Taken away by a user. All its bases are ignored.
    pub removed: bool,
    /// Whether a basis may hold that is not early. Without one, there is no need to look for
    /// another basis when it becomes void. Lean: `only_late_bases_return`.
    pub late: bool,
}

/// What is only needed of an item that becomes valid or void.
#[derive(Clone, Copy, Default)]
struct Links {
    /// Items based on it alone, and sets that contain it.
    uses: List,
    /// What happened to it. If it became a source, or got all its bases within a millisecond, and was
    /// valid at once, that is not stored, as `place` says when. See `born`.
    events: Chain,
}

#[derive(Clone, Copy, Default)]
struct Set {
    /// The latest place of its members.
    place: u64,
    /// How many of its members are not valid.
    missing: u32,
    /// Items based on it.
    uses: Users,
}

/// Most sets are a basis of one item, which is stored right here. Otherwise, this tells which of
/// `Graph::many` has the items. So a set takes 16 bytes.
#[derive(Clone, Copy)]
struct Users(u32);
const MANY: u32 = 1 << 31;

impl Default for Users {
    fn default() -> Users {
        Users(u32::MAX)
    }
}

impl Users {
    #[inline(always)]
    fn get<'a>(&'a self, many: &'a [List], lists: &'a Lists) -> &'a [u32] {
        match self.0 {
            u32::MAX => &[],
            x if x & MANY == 0 => std::slice::from_ref(&self.0),
            i => lists.get(&many[(i ^ MANY) as usize]),
        }
    }

    /// Numbers that one more may take.
    fn growth(self, many: &[List]) -> usize {
        match self.0 {
            u32::MAX => 0,
            x if x & MANY == 0 => 2,
            i => many[(i ^ MANY) as usize].growth(),
        }
    }

    fn len(self, many: &[List]) -> usize {
        match self.0 {
            u32::MAX => 0,
            x if x & MANY == 0 => 1,
            i => many[(i ^ MANY) as usize].len(),
        }
    }

    fn push(&mut self, many: &mut Vec<List>, lists: &mut Lists, x: u32) {
        if self.0 == u32::MAX {
            self.0 = x;
            return;
        }
        if self.0 & MANY == 0 {
            many.push(List::default());
            lists.push(many.last_mut().unwrap(), self.0);
            self.0 = MANY | (many.len() - 1) as u32;
        }
        lists.push(&mut many[(self.0 ^ MANY) as usize], x);
    }

    /// Drops the last one.
    fn pop(&mut self, many: &mut [List], lists: &mut Lists) {
        match self.0 & MANY {
            0 => self.0 = u32::MAX,
            _ => lists.pop(&mut many[(self.0 ^ MANY) as usize]),
        }
    }
}

/// What a user wants to change.
#[derive(Clone, Default, Debug, PartialEq)]
pub(crate) struct Request<'a> {
    /// Items to remove.
    pub take: Cow<'a, [u32]>,
    /// Whether they are replaced by something newer.
    pub replaced: bool,
    /// Removed items to restore.
    pub back: Cow<'a, [u32]>,
    /// An item, and another basis for it. Not together with `take`.
    pub new: Option<(u32, u32)>,
}

/// What a change did.
#[derive(Default, Debug)]
pub(crate) struct Outcome {
    pub void: Vec<u32>,
    pub valid: Vec<u32>,
}

/// The work of one update. Its lists are reused by the next.
#[derive(Default)]
struct Work {
    /// What became void, in rounds.
    down: Vec<u32>,
    /// What became valid.
    up: Vec<u32>,
    /// The same without what was only void for a moment, if `record`.
    fresh: Vec<u32>,
    /// What became valid, but nobody was told yet.
    back: Vec<u32>,
    /// What may have a basis that holds.
    look: Vec<u32>,
    /// What to put back if the update is taken back, last first.
    items: Vec<(u32, Item)>,
    /// Sets, with their numbers of missing members and places.
    sets: Vec<(u32, u32, u64)>,
    chains: Vec<(u32, Chain)>,
    /// How many items were only void for a moment, if `record`.
    brief: usize,
    /// Whether to write history.
    record: bool,
    /// The events before the update.
    first: (usize, usize),
    /// No more steps than this in total.
    limit: u64,
}

impl Work {
    fn clear(&mut self) {
        for l in [&mut self.down, &mut self.up, &mut self.fresh, &mut self.back, &mut self.look] {
            l.clear();
        }
        self.items.clear();
        self.sets.clear();
        self.chains.clear();
        self.brief = 0;
    }

    /// Notes that `x` is valid and was not before the update. Without items that became void, that is
    /// all of `up`.
    fn fresh(&mut self, x: u32) {
        if !self.down.is_empty() {
            self.fresh.push(x);
        }
    }

    fn keep_chain<const UNDO: bool>(&mut self, x: u32, links: &[Links]) {
        if UNDO {
            self.chains.push((x, links[x as usize].events));
        }
    }
}

/// What is known about an item at some time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Past {
    pub valid: bool,
    /// How many of its bases it had.
    pub bases: usize,
    pub source: bool,
    pub removed: bool,
}

/// Items and what they are based on. Call [`begin`](Self::begin) before each update.
pub struct Graph {
    items: Vec<Item>,
    links: Vec<Links>,
    sets: Vec<Set>,
    /// The members of each set.
    members: Vec<List>,
    /// Who uses an item or a set. This is what updates follow.
    lists: Lists,
    /// Who uses the sets that are a basis of several items.
    many: Vec<List>,
    /// What each item is based on: items and sets.
    bases_of: Vec<List>,
    /// The bases of items and the members of sets.
    rest: Lists,
    /// Which items are valid, as one bit for each.
    bits: Vec<u64>,
    /// Finds sets by their members.
    known: Table,
    events: Events,
    /// Later than anything that has happened. Follows real time if that is given.
    clock: u64,
    /// The clock when the current update started.
    start: u64,
    /// First and last time of updates that took more times than a millisecond has.
    long: Vec<(u64, u64)>,
    work: Option<Box<Work>>,
    /// The last event about another basis.
    last_basis: Event,
    /// What has changed since a plan began, as it was then.
    pub(crate) saved: Option<Saved>,
    /// A plan that has taken effect, but has not been copied to the graph in full.
    pending: Option<Arc<Plan>>,
    /// Cores for large updates.
    pub threads: usize,
    /// The most steps of an update without a plan. A plan only pays if others use the graph
    /// meanwhile, or if there are many cores.
    pub small: u64,
    /// The most numbers that each kind of list can hold.
    limit: usize,
    valid: usize,
    /// How often a use of an item or set was followed. For measurements.
    pub steps: u64,
    /// How many items were void only during an update. For measurements.
    pub brief: u64,
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            items: Vec::new(),
            links: Vec::new(),
            sets: Vec::new(),
            members: Vec::new(),
            lists: Lists::default(),
            many: Vec::new(),
            bases_of: Vec::new(),
            rest: Lists::default(),
            bits: Vec::new(),
            known: Table::new(),
            events: Events::default(),
            clock: 1,
            start: 1,
            long: Vec::new(),
            work: None,
            last_basis: Event::new(0, Kind::Basis),
            saved: None,
            pending: None,
            threads: std::thread::available_parallelism().map_or(1, |n| n.get()),
            small: u64::MAX,
            limit: u32::MAX as usize,
            valid: 0,
            steps: 0,
            brief: 0,
        }
    }
}

/// Records that an item became void, or valid at its old place. `item` is as it was before.
#[inline(always)]
fn note_flip(item: &Item, link: &mut Links, events: &mut Events, moment: u32) {
    if link.events.is_empty() && item.place != 0 {
        link.events = Chain::open();
    }
    events.push_at(&mut link.events, moment);
}

/// Records that something happened to an item with this many bases. `item` is as it was before.
#[inline(always)]
fn note(item: &Item, link: &mut Links, bases: usize, events: &mut Events, event: Event) {
    let lacks_first = link.events.is_open() || link.events.is_empty() && item.place != 0;
    if lacks_first {
        note_first(item, link, bases, events, event);
    }
    events.push(&mut link.events, event);
}

/// The first events of an item are not stored as long as they can be told from its place and its
/// bases. Before one of these changes, this stores them.
fn note_first(item: &Item, link: &mut Links, bases: usize, events: &mut Events, event: Event) {
    if !matches!(event.kind(), Kind::Rose | Kind::Moved | Kind::Basis | Kind::Source) {
        if link.events.is_empty() {
            link.events = Chain::open();
        }
        return;
    }
    let mut later: Vec<Event> = events.until(link.events, u64::MAX).collect();
    later.reverse();
    link.events = Chain::default();
    // If this is about another basis, that one is in the list already.
    let bases = bases - (event.kind() == Kind::Basis) as usize;
    for e in born(item, bases).chain(later) {
        events.push(&mut link.events, e);
    }
}

/// The first events of an item for which they are not stored: it became valid at once, and got these
/// bases in that millisecond.
fn born(item: &Item, bases: usize) -> impl DoubleEndedIterator<Item = Event> + use<> {
    let place = item.place;
    let first = Event::new(place, if item.source { Kind::BornSource } else { Kind::BornBasis });
    let more = if item.source { 0 } else { bases.saturating_sub(1) };
    std::iter::once(first).chain((0..more).map(move |_| Event::new(place, Kind::Basis)))
}

#[inline(always)]
fn set_bit(bits: &mut [u64], x: u32, to: bool) {
    let word = &mut bits[x as usize / 64];
    *word = *word & !(1 << (x % 64)) | (to as u64) << (x % 64);
}

fn hash(members: &[u32]) -> u32 {
    let mut h = members.len() as u64;
    for &m in members {
        h = (h ^ m as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^= h >> 32;
    }
    h as u32
}

impl Graph {
    /// Number of items, valid or not.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether there are no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Number of valid items.
    pub fn valid(&self) -> usize {
        self.valid
    }

    /// Number of sets of inputs that are stored on their own.
    pub fn sets(&self) -> usize {
        self.sets.len()
    }

    /// Whether the item is a source or has a basis that holds.
    pub fn is_valid(&self, x: u32) -> bool {
        if self.pending.is_none() {
            return self.bits[x as usize / 64] >> (x % 64) & 1 != 0;
        }
        self.item(x).valid
    }

    /// Whether a user has removed the item.
    pub fn is_removed(&self, x: u32) -> bool {
        self.item(x).removed
    }

    /// Whether the item was added without a basis.
    pub fn is_source(&self, x: u32) -> bool {
        self.item(x).source
    }

    /// Bytes in use for the graph. Arrays can have reserved more, which takes no memory until it
    /// is used.
    pub fn bytes(&self) -> usize {
        self.items.len() * size_of::<Item>()
            + self.links.len() * size_of::<Links>()
            + self.sets.len() * size_of::<Set>()
            + self.members.len() * size_of::<List>()
            + (self.bases_of.len() + self.many.len()) * size_of::<List>()
            + self.rest.bytes()
            + 8 * self.bits.len()
            + self.lists.bytes()
            + self.known.bytes()
            + self.events.bytes()
    }

    /// Bytes in use for what happened in the past.
    pub fn history_bytes(&self) -> usize {
        self.events.bytes()
    }

    /// Starts an update at a time, in milliseconds since 1970. Time never goes back: if this
    /// is earlier than the last update, it counts as that time. Lean: `clock_can_jump`.
    pub fn begin(&mut self, ms: u64) {
        if let Some(long) = self.long_update() {
            self.long.push(long);
        }
        self.clock = self.clock.max(ms.saturating_sub(EPOCH) << SUB);
        self.start = self.clock;
    }

    /// When the current update started, in milliseconds since 1970.
    pub(crate) fn started(&self) -> u64 {
        Graph::ms(self.start)
    }

    /// The last update, if it took longer than its millisecond.
    fn long_update(&self) -> Option<(u64, u64)> {
        let end = self.clock - 1;
        (end > self.start && end >> SUB > self.start >> SUB).then_some((self.start, end))
    }

    /// The last time within a millisecond, for questions about the past. An update that was
    /// not finished by then does not count.
    pub(crate) fn time(&self, ms: u64) -> u64 {
        let t = ((ms.saturating_sub(EPOCH) + 1) << SUB) - 1;
        let i = self.long.partition_point(|l| l.0 <= t);
        let last = self.long_update().filter(|l| l.0 <= t);
        match last.or(i.checked_sub(1).map(|i| self.long[i])) {
            Some((start, end)) if t < end => start - 1,
            _ => t,
        }
    }

    /// Milliseconds since 1970 of a time.
    pub(crate) fn ms(time: u64) -> u64 {
        (time >> SUB) + EPOCH
    }

    #[doc(hidden)]
    pub fn limit(&mut self, numbers: usize) {
        self.limit = numbers;
    }

    /// Records another basis, which is in the list of bases already. `old` is the item before, and
    /// `valid` whether it is valid now.
    fn note_new(&mut self, x: u32, old: &Item, basis: u32, valid: bool) {
        let kind = if basis == SOURCE { Kind::Source } else { Kind::Basis };
        let mut event = Event::new(self.tick(), kind);
        // Times within a millisecond only matter for the order in which things happen to an item.
        let last = self.last_basis;
        let same = Graph::ms(last.time()) == Graph::ms(event.time());
        if basis != SOURCE && same && self.last_change(x) <= last.time() {
            event = last;
        } else if basis != SOURCE {
            self.last_basis = event;
        }
        if self.links[x as usize].events.is_empty() {
            let first = old.place == 0 && valid;
            let same = Graph::ms(old.place) == Graph::ms(event.time());
            if first || old.valid && !old.source && basis != SOURCE && same {
                return; // The place of the item says it all. See `born`.
            }
        }
        self.note(x, old, event);
    }

    /// Makes sure that whatever happens in one update can be recorded, as it cannot stop
    /// halfway. No item gets more than five events, and one for each basis if none was stored.
    pub(crate) fn has_room(&self, numbers: usize) -> Result<(), Full> {
        let events = self.events.len() + 5 * (self.items.len() + 1) + self.rest.len();
        if events > self.limit || self.lists.len().max(self.rest.len()) + numbers > self.limit {
            return Err(Full);
        }
        Ok(())
    }

    /// Whether another item and another set can be added.
    pub(crate) fn has_numbers(&self) -> Result<(), Full> {
        if self.items.len() < SET as usize && self.sets.len() < SET as usize - 1 {
            return Ok(());
        }
        Err(Full)
    }

    /// When the item was replaced by something newer.
    pub(crate) fn replaced(&self, x: u32) -> Option<u64> {
        if !self.is_removed(x) {
            return None;
        }
        let gone = |e: &Event| matches!(e.kind(), Kind::Removed | Kind::Replaced);
        let last = self.until(x, u64::MAX).find(gone)?;
        (last.kind() == Kind::Replaced).then(|| last.time())
    }

    /// `item` is as it was before the event.
    fn note(&mut self, x: u32, item: &Item, event: Event) {
        let bases = self.bases_of[x as usize].len();
        note(item, &mut self.links[x as usize], bases, &mut self.events, event);
    }

    /// Adds an item that is not based on anything yet. It is void.
    pub fn add_item(&mut self) -> Result<u32, Full> {
        let x = u32::try_from(self.items.len()).ok().filter(|&x| x < SET).ok_or(Full)?;
        self.new_bit(false);
        self.items.push(Item::default());
        self.links.push(Links::default());
        self.bases_of.push(List::default());
        Ok(x)
    }

    /// Makes room for one more item in `bits`. Call this before it is added to `items`.
    fn new_bit(&mut self, valid: bool) {
        self.bits.resize(self.items.len() / 64 + 1, 0);
        set_bit(&mut self.bits, self.items.len() as u32, valid);
    }

    /// Makes the item a source. Returns what became valid.
    pub fn add_source(&mut self, x: u32) -> Result<Vec<u32>, Full> {
        self.has_room(0)?;
        Ok(self.update(&Request { new: Some((x, SOURCE)), ..Request::default() }).valid)
    }

    /// Adds a basis: `x` follows from all of `inputs` together, which must not be empty.
    /// Puts `inputs` in order and drops repetitions. Returns what became valid.
    pub fn add_basis(&mut self, x: u32, inputs: &mut Vec<u32>) -> Result<Vec<u32>, Full> {
        let basis = self.basis(x, inputs)?;
        Ok(self.update(&Request { new: Some((x, basis)), ..Request::default() }).valid)
    }

    /// The number that stands for `inputs` as a basis of `x`. Makes sure that there is room for it.
    pub(crate) fn basis(&mut self, x: u32, inputs: &mut Vec<u32>) -> Result<u32, Full> {
        inputs.sort_unstable();
        inputs.dedup();
        let grow = |x: u32| self.links[x as usize].uses.growth() + 2;
        let numbers = inputs.iter().map(|&i| grow(i)).sum::<usize>()
            + self.bases_of[x as usize].growth()
            + inputs.len();
        self.has_room(numbers)?;
        if let [one] = inputs[..] {
            return Ok(one);
        }
        match self.find_set(inputs) {
            Some(s) => {
                self.has_room(numbers + self.sets[s as usize].uses.growth(&self.many))?;
                Ok(SET | s)
            }
            None => Ok(SET | self.new_set(inputs)?),
        }
    }

    fn has_basis(&self, x: u32, basis: u32) -> bool {
        match basis {
            SOURCE => self.items[x as usize].source,
            _ => self.rest.get(&self.bases_of[x as usize]).contains(&basis),
        }
    }

    /// Stores that `x` has a basis, without any consequences yet.
    fn link(&mut self, x: u32, basis: u32) {
        self.save_item(x);
        if basis == SOURCE {
            self.items[x as usize].source = true;
            return;
        }
        self.rest.push(&mut self.bases_of[x as usize], basis);
        if basis & SET != 0 {
            self.save_set(basis ^ SET);
            let uses = &mut self.sets[(basis ^ SET) as usize].uses;
            uses.push(&mut self.many, &mut self.lists, x);
        } else {
            self.save_item(basis);
            self.lists.push(&mut self.links[basis as usize].uses, x);
        }
    }

    /// Takes back the last [`link`](Self::link).
    fn unlink(&mut self, x: u32, basis: u32) {
        if basis == SOURCE {
            self.items[x as usize].source = false;
            return;
        }
        self.rest.pop(&mut self.bases_of[x as usize]);
        if basis & SET != 0 {
            let uses = &mut self.sets[(basis ^ SET) as usize].uses;
            uses.pop(&mut self.many, &mut self.lists);
        } else {
            self.lists.pop(&mut self.links[basis as usize].uses);
        }
    }

    fn find_set(&self, members: &[u32]) -> Option<u32> {
        self.known.get(hash(members), |s| self.rest.get(&self.members[s as usize]) == members)
    }

    fn new_set(&mut self, members: &[u32]) -> Result<u32, Full> {
        let s = u32::try_from(self.sets.len()).ok().filter(|&s| s < SET - 1).ok_or(Full)?;
        for &m in members {
            self.settle(m);
            self.save_item(m);
        }
        let list = self.rest.exact(members);
        let mut set = Set { place: self.latest(members), ..Set::default() };
        for &m in members {
            self.lists.push(&mut self.links[m as usize].uses, SET | s);
            set.missing += !self.items[m as usize].valid as u32;
        }
        self.sets.push(set);
        self.members.push(list);
        self.known.insert(hash(members), s);
        Ok(s)
    }

    /// The latest place of some items. That of a set is this, so that a basis is early exactly
    /// if all its inputs are. Lean: `latest_is_enough`.
    fn latest(&self, members: &[u32]) -> u64 {
        members.iter().map(|&m| self.items[m as usize].place).max().unwrap_or(0)
    }

    /// The place of a basis, if all of it is valid.
    fn holds(&self, basis: u32) -> Option<u64> {
        if basis & SET != 0 {
            let set = &self.sets[(basis ^ SET) as usize];
            (set.missing == 0).then_some(set.place)
        } else {
            let item = &self.items[basis as usize];
            item.valid.then_some(item.place)
        }
    }

    /// Removes items, whatever they are based on. Returns what became void, including them.
    pub fn remove(&mut self, xs: &[u32]) -> Result<Vec<u32>, Full> {
        self.has_room(0)?;
        Ok(self.update(&Request { take: xs.into(), ..Request::default() }).void)
    }

    /// Takes back the removal of items. Returns what became valid.
    pub fn restore(&mut self, xs: &[u32]) -> Result<Vec<u32>, Full> {
        self.has_room(0)?;
        Ok(self.update(&Request { back: xs.into(), ..Request::default() }).valid)
    }

    /// What [`remove`](Self::remove) would return. Everything is as before afterwards.
    pub fn dry_remove(&mut self, xs: &[u32]) -> Vec<u32> {
        let request = Request { take: xs.into(), ..Request::default() };
        let small = self.small;
        self.small = small.min(1 << 20);
        let out = self.try_dry(&request);
        self.small = small;
        if let Some(out) = out {
            return out.void;
        }
        let mut plan = Plan::new(self, &request);
        plan.run(&*self, self.threads);
        plan.outcome().void
    }

    /// Makes a change with everything that follows from it.
    pub(crate) fn update(&mut self, request: &Request) -> Outcome {
        if let Some(out) = self.try_update(request) {
            return out;
        }
        let mut plan = Plan::new(self, request);
        plan.run(&*self, self.threads);
        let plan = self.attach(plan);
        let out = plan.outcome();
        plan.parts().for_each(|part| self.copy(part));
        self.detach();
        out
    }

    /// The same, if it is small. Otherwise nothing changes, and this returns `None`.
    pub(crate) fn try_update(&mut self, request: &Request) -> Option<Outcome> {
        self.attempt(request, false)
    }

    /// What [`try_update`](Self::try_update) would return. Everything is as before afterwards.
    pub(crate) fn try_dry(&mut self, request: &Request) -> Option<Outcome> {
        self.attempt(request, true)
    }

    fn attempt(&mut self, request: &Request, dry: bool) -> Option<Outcome> {
        let mut work = self.work.take().unwrap_or_default();
        let undo = dry || self.small != u64::MAX || self.saved.is_some();
        let out = match (self.pending.is_some(), undo) {
            (false, false) => self.attempt_with::<false, false>(&mut work, request, dry),
            (false, true) => self.attempt_with::<false, true>(&mut work, request, dry),
            (true, _) => self.attempt_with::<true, true>(&mut work, request, dry),
        };
        self.work = Some(work);
        out
    }

    /// `PENDING` tells whether there is a plan that has not been copied in full. Items are
    /// then copied before they are used. With `UNDO`, everything can be taken back.
    fn attempt_with<const PENDING: bool, const UNDO: bool>(
        &mut self,
        work: &mut Work,
        request: &Request,
        dry: bool,
    ) -> Option<Outcome> {
        work.clear();
        work.limit = self.steps.saturating_add(self.small);
        work.record = !dry;
        work.first = self.events.mark();
        let clock = self.clock;
        let new = request.new.filter(|&(x, basis)| {
            self.settle(x);
            if basis != SOURCE {
                self.settle_basis(basis);
            }
            !self.has_basis(x, basis)
        });
        let new = new.map(|(x, basis)| {
            let old = self.items[x as usize];
            self.link(x, basis);
            let place = if basis == SOURCE { Some(0) } else { self.holds(basis) };
            if work.record {
                work.keep_chain::<UNDO>(x, &self.links);
                let back = !old.removed || request.back.contains(&x);
                self.note_new(x, &old, basis, old.valid || place.is_some() && back);
            }
            if !old.valid {
                work.look.push(x);
            } else if let Some(place) = place {
                work.items.push((x, old));
                let item = &mut self.items[x as usize];
                item.early += (place < old.place) as u32;
                item.late |= place >= old.place;
            }
            (x, basis, old)
        });
        let kind = if request.replaced { Kind::Replaced } else { Kind::Removed };
        for &x in request.take.iter() {
            self.settle(x);
            let old = self.items[x as usize];
            if !old.removed {
                if work.record {
                    work.keep_chain::<UNDO>(x, &self.links);
                    let event = Event::new(self.tick(), kind);
                    self.note(x, &old, event);
                }
                work.items.push((x, old));
                let item = &mut self.items[x as usize];
                item.removed = true;
                if item.valid {
                    item.early = 0;
                    work.down.push(x);
                }
            }
        }
        for &x in request.back.iter() {
            self.settle(x);
            let old = self.items[x as usize];
            if old.removed {
                if work.record {
                    work.keep_chain::<UNDO>(x, &self.links);
                    let event = Event::new(self.tick(), Kind::Restored);
                    self.note(x, &old, event);
                }
                work.items.push((x, old));
                self.items[x as usize].removed = false;
                work.look.push(x);
            }
        }
        // The rest happens after what the user did. There is one time for each round that makes items
        // void, and one for each item that becomes valid.
        let asked = work.look.len();
        let done = self.sink::<PENDING, UNDO>(work) && self.rise::<PENDING, UNDO>(work, asked);
        let out = done.then(|| self.outcome(work));
        if !done || dry {
            self.take_back(work, PENDING);
            self.clock = clock;
            if let Some((x, basis, old)) = new {
                self.unlink(x, basis);
                self.items[x as usize] = old;
            }
            return out;
        }
        if let Some(saved) = &mut self.saved {
            for &(x, item) in work.items.iter() {
                let link = &self.links[x as usize];
                saved.item(x, item, link.uses.len(), self.bases_of[x as usize].len());
            }
            for &(s, missing, place) in work.sets.iter() {
                saved.set(s, missing, place, self.sets[s as usize].uses.len(&self.many));
            }
        }
        self.brief += work.brief as u64;
        self.valid = self.valid + work.up.len() - work.down.len();
        if work.items.capacity() + work.sets.capacity() > 1 << 20 {
            // Memory for an exceptional update is not worth keeping.
            *work = Work::default();
        }
        out
    }

    /// Puts everything back as it was before an update.
    fn take_back(&mut self, work: &mut Work, pending: bool) {
        for (s, missing, place) in work.sets.drain(..).rev() {
            let set = &mut self.sets[s as usize];
            (set.missing, set.place) = (missing, place);
        }
        for (x, item) in work.items.drain(..).rev() {
            self.items[x as usize] = item;
            set_bit(&mut self.bits, x, item.valid);
        }
        for (x, chain) in work.chains.drain(..).rev() {
            self.links[x as usize].events = chain;
        }
        if !pending {
            // Otherwise, there can be events of the plan among them.
            self.events.go_back(work.first);
        }
    }

    fn outcome(&self, work: &Work) -> Outcome {
        let Work { down, up, .. } = work;
        if up.is_empty() || down.is_empty() {
            return Outcome { void: down.clone(), valid: up.clone() };
        }
        // Items that were only void for a moment have not become void for anyone who looks.
        let valid = match work.record {
            true => work.fresh.clone(),
            false => {
                let fell: HashSet<u32> = down.iter().copied().collect();
                up.iter().copied().filter(|x| !fell.contains(x)).collect()
            }
        };
        let void = down.iter().copied().filter(|&x| !self.items[x as usize].valid);
        Outcome { void: void.collect(), valid }
    }

    /// Records that an item became valid, for a plan. Lean: `places_change_only_on_rise`.
    fn note_rise(&mut self, x: u32, old: &Item, moved: bool, time: u64, brief: bool) {
        let first = self.links[x as usize].events.is_empty() && old.place == 0;
        let kind = match (brief, moved) {
            _ if first => return,
            (true, false) => return,
            (true, true) => Kind::Moved,
            (false, true) => Kind::Rose,
            (false, false) => Kind::Returned,
        };
        self.note(x, old, Event::new(time, kind));
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock - 1
    }

    /// Voids what has no early basis left, in rounds. The first is `work.down`. What may have
    /// another basis goes to `work.look`. Returns whether this is within the limit of steps.
    /// Lean: `sinkRounds`.
    fn sink<const PENDING: bool, const UNDO: bool>(&mut self, work: &mut Work) -> bool {
        /// A basis of `y`, with this place, no longer holds. Lean: `count_is_kept`.
        #[inline(always)]
        fn lose<const UNDO: bool>(items: &mut [Item], work: &mut Work, y: u32, place: u64) {
            let item = &mut items[y as usize];
            if item.valid && place < item.place && item.early > 0 {
                if UNDO {
                    work.items.push((y, *item));
                }
                item.early -= 1;
                if item.early == 0 {
                    work.down.push(y);
                }
            }
        }
        let mut at = 0;
        while at < work.down.len() {
            let end = work.down.len();
            let fell = Event::new(self.tick(), Kind::Fell);
            let fell = if work.record { self.events.moment(fell) } else { 0 };
            while at < end {
                let x = work.down[at];
                at += 1;
                if PENDING {
                    self.settle_uses(x);
                }
                let Graph { items, links, sets, lists, many, steps, events, bits, .. } = self;
                let (item, link) = (&mut items[x as usize], &mut links[x as usize]);
                item.valid = false;
                set_bit(bits, x, false);
                if item.late && !item.removed {
                    work.look.push(x);
                }
                if work.record {
                    if UNDO {
                        work.chains.push((x, link.events));
                    }
                    note_flip(item, link, events, fell);
                }
                let place = item.place;
                let uses = lists.get(&link.uses);
                *steps += uses.len() as u64;
                if UNDO && *steps > work.limit {
                    return false;
                }
                for &u in uses {
                    if u & SET == 0 {
                        lose::<UNDO>(items, work, u, place);
                        continue;
                    }
                    let set = &mut sets[(u ^ SET) as usize];
                    if UNDO {
                        work.sets.push((u ^ SET, set.missing, set.place));
                    }
                    set.missing += 1;
                    if set.missing == 1 {
                        let uses = set.uses.get(many, lists);
                        *steps += uses.len() as u64;
                        if UNDO && *steps > work.limit {
                            return false;
                        }
                        for &y in uses {
                            lose::<UNDO>(items, work, y, set.place);
                        }
                    }
                }
            }
        }
        true
    }

    /// Makes valid what has a basis that holds, starting from the items in `work.look`. An item
    /// that gets back an early basis returns to its place at once. Others wait in `look` for a new
    /// place, first come, first served, so that few bases are late. The first `asked` items are
    /// those that the update is about. Lean: `any_order_returns`, `returns_to_its_place`.
    fn rise<const PENDING: bool, const UNDO: bool>(
        &mut self,
        work: &mut Work,
        asked: usize,
    ) -> bool {
        // These were removed or got another basis, so their early bases are not counted yet.
        for i in 0..asked {
            let x = work.look[i];
            if PENDING {
                self.settle_bases(x);
            }
            let old = self.items[x as usize];
            if old.place == 0 || old.removed {
                continue; // It needs a new place, or stays void.
            }
            if UNDO {
                work.items.push((x, old));
            }
            let (holding, early) = self.count(x, &old);
            let item = &mut self.items[x as usize];
            (item.early, item.late) = (early, holding != early);
            if UNDO && self.steps > work.limit {
                return false;
            }
        }
        for &x in &work.look[..asked] {
            let item = &mut self.items[x as usize];
            if item.early > 0 && !item.valid {
                item.valid = true;
                set_bit(&mut self.bits, x, true);
                work.back.push(x);
            }
        }
        // Only of these, bases can hold that were not gained here.
        let unknown = work.look.len();
        let (mut looked, mut returned) = (0, None);
        loop {
            // The last one first, as what it needs is likely to be in the cache still.
            while let Some(x) = work.back.pop() {
                work.up.push(x);
                if PENDING {
                    self.settle_uses(x);
                }
                if work.record {
                    // All that return to their places do so at the same time.
                    let (time, moment) = *returned.get_or_insert_with(|| {
                        let time = self.tick();
                        (time, self.events.moment(Event::new(time, Kind::Returned)))
                    });
                    if !UNDO && work.down.is_empty() {
                        // Nothing became void in this update, which is what most do.
                        let link = &mut self.links[x as usize];
                        note_flip(&self.items[x as usize], link, &mut self.events, moment);
                        if !self.spread::<UNDO>(work, x) {
                            return false;
                        }
                        continue;
                    }
                    let item = self.items[x as usize];
                    self.record_rise::<UNDO>(work, x, &item, false, time);
                }
                if !self.spread::<UNDO>(work, x) {
                    return false;
                }
            }
            let Some(&x) = work.look.get(looked) else { return true };
            looked += 1;
            if PENDING {
                if looked <= unknown {
                    self.settle_bases(x);
                }
                self.settle_uses(x);
            }
            let old = self.items[x as usize];
            if old.valid || old.removed {
                continue;
            }
            // All others had no basis that holds, or they would have been valid. So what they gained is
            // all they have. Lean: `gained_is_all`.
            let (holding, early) =
                if looked <= unknown { self.count(x, &old) } else { (old.early, 0) };
            if UNDO && self.steps > work.limit {
                return false;
            }
            if UNDO {
                work.items.push((x, old));
            }
            if holding == 0 {
                self.items[x as usize].late = false;
                continue;
            }
            // Its old place if it has an early basis there, otherwise a new one.
            let time = self.tick();
            let new = old.place == 0 || early == 0;
            let place = if new { time } else { old.place };
            let early = if new { holding } else { early };
            let late = holding != early;
            self.items[x as usize] = Item { valid: true, place, early, late, ..old };
            set_bit(&mut self.bits, x, true);
            if work.record {
                self.record_rise::<UNDO>(work, x, &old, new, time);
            }
            work.up.push(x);
            if !self.spread::<UNDO>(work, x) {
                return false;
            }
        }
    }

    /// How many bases of an item hold, and how many of them are early.
    fn count(&mut self, x: u32, item: &Item) -> (u32, u32) {
        let bases = self.rest.get(&self.bases_of[x as usize]);
        let (mut holding, mut early) = (item.source as u32, item.source as u32);
        for &b in bases {
            if let Some(place) = self.holds(b) {
                holding += 1;
                early += (place < item.place) as u32;
            }
        }
        self.steps += bases.len() as u64;
        (holding, early)
    }

    /// Records that an item became valid. `old` has its last place.
    #[inline(always)]
    fn record_rise<const UNDO: bool>(
        &mut self,
        work: &mut Work,
        x: u32,
        old: &Item,
        moved: bool,
        time: u64,
    ) {
        let link = &mut self.links[x as usize];
        if UNDO {
            work.chains.push((x, link.events));
        }
        if link.events.is_empty() && old.place == 0 {
            work.fresh(x);
            return; // Its place says it all.
        }
        let new = Event::new(time, if moved { Kind::Moved } else { Kind::Returned });
        if !work.down.is_empty() && self.events.takes_back(&mut link.events, work.first.0) {
            // It was only void for a moment, so there is no record of that.
            work.brief += 1;
            if moved {
                note(old, link, self.bases_of[x as usize].len(), &mut self.events, new);
            }
            return;
        }
        work.fresh(x);
        if moved {
            let rose = Event::new(time, Kind::Rose);
            note(old, link, self.bases_of[x as usize].len(), &mut self.events, rose);
        } else {
            let moment = self.events.moment(new);
            note_flip(old, link, &mut self.events, moment);
        }
    }

    /// Tells what uses an item that it is valid again.
    #[inline(always)]
    fn spread<const UNDO: bool>(&mut self, work: &mut Work, x: u32) -> bool {
        /// A basis of `y`, with this place, holds again. Lean: `count_is_kept_on_return`.
        #[inline(always)]
        fn gain<const UNDO: bool>(
            items: &mut [Item],
            bits: &mut [u64],
            work: &mut Work,
            y: u32,
            place: u64,
        ) {
            let item = &mut items[y as usize];
            if item.removed {
                return;
            }
            if UNDO {
                work.items.push((y, *item));
            }
            match (item.valid, place < item.place) {
                (true, true) => item.early += 1,
                (true, false) => item.late = true,
                (false, true) => {
                    // What it waited with is late.
                    item.late |= item.early > 0;
                    item.early = 1;
                    item.valid = true;
                    set_bit(bits, y, true);
                    work.back.push(y);
                }
                (false, false) => {
                    // While it waits, this counts all bases that hold.
                    item.early += 1;
                    if item.early == 1 {
                        work.look.push(y);
                    }
                }
            }
        }
        let Graph { items, links, sets, lists, many, steps, bits, .. } = self;
        let place = items[x as usize].place;
        let uses = lists.get(&links[x as usize].uses);
        *steps += uses.len() as u64;
        if UNDO && *steps > work.limit {
            return false;
        }
        for &u in uses {
            if u & SET == 0 {
                gain::<UNDO>(items, bits, work, u, place);
                continue;
            }
            let set = &mut sets[(u ^ SET) as usize];
            if UNDO {
                work.sets.push((u ^ SET, set.missing, set.place));
            }
            set.missing -= 1;
            set.place = set.place.max(place); // Places never go back.
            if set.missing == 0 {
                let uses = set.uses.get(many, lists);
                *steps += uses.len() as u64;
                if UNDO && *steps > work.limit {
                    return false;
                }
                for &y in uses {
                    gain::<UNDO>(items, bits, work, y, set.place);
                }
            }
        }
        true
    }

    // What a plan reads: the graph as it was when `saved` began.

    pub(crate) fn save_item(&mut self, x: u32) {
        if let Some(saved) = &mut self.saved {
            let link = &self.links[x as usize];
            let bases = self.bases_of[x as usize].len();
            saved.item(x, self.items[x as usize], link.uses.len(), bases);
        }
    }

    fn save_set(&mut self, s: u32) {
        if let Some(saved) = &mut self.saved {
            let set = &self.sets[s as usize];
            saved.set(s, set.missing, set.place, set.uses.len(&self.many));
        }
    }

    /// Begins to save what changes, for a plan.
    pub(crate) fn save(&mut self) -> Option<Saved> {
        self.saved.replace(Saved::new(self.items.len(), self.sets.len()))
    }

    /// Items and sets.
    pub(crate) fn then_len(&self) -> (usize, usize) {
        self.saved.as_ref().map_or((self.items.len(), self.sets.len()), |s| s.len)
    }

    #[inline(always)]
    pub(crate) fn then_item(&self, x: u32) -> Item {
        match &self.saved {
            Some(saved) if saved.has_item(x) => saved.items[&x].item,
            _ => self.items[x as usize],
        }
    }

    /// How many members of a set are missing, and its place.
    #[inline(always)]
    pub(crate) fn then_set(&self, s: u32) -> (u32, u64) {
        match &self.saved {
            Some(saved) if saved.has_set(s) => (saved.sets[&s].missing, saved.sets[&s].place),
            _ => (self.sets[s as usize].missing, self.sets[s as usize].place),
        }
    }

    #[inline(always)]
    pub(crate) fn then_uses(&self, x: u32) -> &[u32] {
        let all = self.lists.get(&self.links[x as usize].uses);
        match &self.saved {
            Some(saved) if saved.has_item(x) => &all[..saved.items[&x].uses],
            _ => all,
        }
    }

    #[inline(always)]
    pub(crate) fn then_set_uses(&self, s: u32) -> &[u32] {
        let all = self.sets[s as usize].uses.get(&self.many, &self.lists);
        match &self.saved {
            Some(saved) if saved.has_set(s) => &all[..saved.sets[&s].uses],
            _ => all,
        }
    }

    #[inline(always)]
    pub(crate) fn then_bases(&self, x: u32) -> &[u32] {
        let all = self.rest.get(&self.bases_of[x as usize]);
        match &self.saved {
            Some(saved) if saved.has_item(x) => &all[..saved.items[&x].bases],
            _ => all,
        }
    }

    pub(crate) fn members(&self, s: u32) -> &[u32] {
        self.rest.get(&self.members[s as usize])
    }

    // How a plan takes effect. Lean: `copying_is_invisible`.

    /// Lets a finished plan take effect. The rest of [`copy`](Self::copy) can wait.
    pub(crate) fn attach(&mut self, mut plan: Plan) -> Arc<Plan> {
        self.saved = None;
        let request = std::mem::take(&mut plan.request);
        let new = request.new.filter(|&(x, basis)| !self.has_basis(x, basis));
        let note = |g: &mut Graph, x: u32, kind: Kind| {
            let (event, item) = (Event::new(g.tick(), kind), g.items[x as usize]);
            g.note(x, &item, event);
        };
        if let Some((x, basis)) = new {
            let old = self.items[x as usize];
            let valid = plan.is_valid(self, x);
            self.link(x, basis);
            self.note_new(x, &old, basis, valid);
        }
        for &x in request.take.iter() {
            if !self.items[x as usize].removed {
                note(self, x, if request.replaced { Kind::Replaced } else { Kind::Removed });
                self.items[x as usize].removed = true;
            }
        }
        for &x in request.back.iter() {
            if self.items[x as usize].removed {
                note(self, x, Kind::Restored);
                self.items[x as usize].removed = false;
            }
        }
        plan.start = self.clock;
        self.clock += plan.now as u64;
        self.steps += plan.steps;
        self.valid = (self.valid as i64 + plan.more) as usize;
        let plan = Arc::new(plan);
        self.pending = Some(plan.clone());
        plan
    }

    /// Copies a part of the pending plan.
    pub(crate) fn copy(&mut self, part: &[u32]) {
        for &x in part {
            if x & SET == 0 {
                self.settle(x);
            } else {
                self.settle_set(x ^ SET);
            }
        }
    }

    /// Lets go of the pending plan after all of it was copied.
    pub(crate) fn detach(&mut self) -> Option<Arc<Plan>> {
        self.pending.take()
    }

    /// Copies an item from the pending plan, if there is one that changes it.
    fn settle(&mut self, x: u32) {
        let Some(plan) = &self.pending else { return };
        let old = self.items[x as usize];
        let Some((item, rise, time)) = plan.item(x, old) else { return };
        plan.copied(x);
        self.save_item(x);
        self.items[x as usize] = item;
        set_bit(&mut self.bits, x, item.valid);
        if old.valid && !item.valid {
            self.note(x, &old, Event::new(time, Kind::Fell));
        } else if rise {
            self.brief += old.valid as u64;
            self.note_rise(x, &old, item.place != old.place, time, old.valid);
        }
    }

    fn settle_set(&mut self, s: u32) {
        let Some(plan) = &self.pending else { return };
        let set = &self.sets[s as usize];
        if let Some((missing, place)) = plan.set(s, set.missing, set.place) {
            plan.copied_set(s);
            self.save_set(s);
            let set = &mut self.sets[s as usize];
            (set.missing, set.place) = (missing, place);
        }
    }

    fn settle_basis(&mut self, b: u32) {
        if b & SET == 0 {
            self.settle(b);
        } else {
            self.settle_set(b ^ SET);
        }
    }

    fn settle_bases(&mut self, x: u32) {
        self.settle(x);
        for i in 0..self.bases_of[x as usize].len() {
            self.settle_basis(self.rest.at(self.bases_of[x as usize], i));
        }
    }

    /// Everything that a change of `x` touches.
    fn settle_uses(&mut self, x: u32) {
        for i in 0..self.links[x as usize].uses.len() {
            let u = self.lists.at(self.links[x as usize].uses, i);
            self.settle_basis(u);
            if u & SET != 0 {
                let uses = self.sets[(u ^ SET) as usize].uses;
                for i in 0..uses.len(&self.many) {
                    self.settle(uses.get(&self.many, &self.lists)[i]);
                }
            }
        }
    }

    /// An item as it is now, copied or not.
    fn item(&self, x: u32) -> Item {
        let item = self.items[x as usize];
        match &self.pending {
            None => item,
            Some(plan) => plan.item(x, item).map_or(item, |p| p.0),
        }
    }

    /// What the pending plan has yet to record.
    fn unrecorded(&self, x: u32) -> Option<Event> {
        let plan = self.pending.as_ref()?;
        let old = self.items[x as usize];
        let (item, rise, time) = plan.item(x, old)?;
        if old.valid && !item.valid {
            return Some(Event::new(time, Kind::Fell));
        }
        let kind = match (rise, old.valid, item.place != old.place) {
            (false, ..) | (_, true, false) => return None,
            _ if old.place == 0 && self.links[x as usize].events.is_empty() => return None,
            (_, true, true) => Kind::Moved,
            (_, false, true) => Kind::Rose,
            (_, false, false) => Kind::Returned,
        };
        Some(Event::new(time, kind))
    }

    /// The bases of an item, each as its inputs.
    pub fn bases(&self, x: u32) -> impl Iterator<Item = &[u32]> + '_ {
        self.rest.get(&self.bases_of[x as usize]).iter().map(|b| {
            if b & SET != 0 {
                self.rest.get(&self.members[(b ^ SET) as usize])
            } else {
                std::slice::from_ref(b)
            }
        })
    }

    /// The items that have a basis with `x` in it. One can come up more than once.
    pub fn users(&self, x: u32) -> impl Iterator<Item = u32> + '_ {
        self.lists
            .get(&self.links[x as usize].uses)
            .iter()
            .flat_map(|u| {
                if u & SET != 0 {
                    self.sets[(u ^ SET) as usize].uses.get(&self.many, &self.lists)
                } else {
                    std::slice::from_ref(u)
                }
            })
            .copied()
    }

    /// The events of an item, in order of time.
    pub(crate) fn events(&self, x: u32) -> Vec<Event> {
        let mut all: Vec<Event> = self.until(x, u64::MAX).collect();
        all.reverse();
        all
    }

    /// The events until a time, the last one first.
    fn until(&self, x: u32, t: u64) -> impl Iterator<Item = Event> + '_ {
        let (mut item, events) = (self.items[x as usize], self.links[x as usize].events);
        if item.place == 0 {
            item = self.item(x);
        }
        let lacks_first = events.is_empty() || events.is_open();
        let none = lacks_first && item.place != 0 && item.place <= t;
        let bases = self.bases_of[x as usize].len();
        let none = none.then(|| born(&item, bases).rev()).into_iter().flatten();
        let last = self.unrecorded(x).filter(|e| e.time() <= t);
        last.into_iter().chain(self.events.until(events, t)).chain(none)
    }

    /// The last thing until a time that tells whether the item is valid.
    fn flip(&self, x: u32, t: u64) -> Option<Event> {
        self.until(x, t).find(|e| e.is_flip())
    }

    /// Whether the item was valid at a time. Lean: `lookup_is_exact`.
    pub(crate) fn valid_at(&self, x: u32, t: u64) -> bool {
        self.flip(x, t).is_some_and(|e| e.kind() != Kind::Fell)
    }

    /// The place that an item had at a time.
    fn place_at(&self, x: u32, t: u64) -> u64 {
        // A place that it got later would be the one it has now.
        match self.item(x).place {
            place if place <= t => place,
            _ => self.until(x, t).find(|e| e.is_place()).map_or(0, |e| e.time()),
        }
    }

    /// When something last happened to the item.
    pub(crate) fn last_change(&self, x: u32) -> u64 {
        let last = self.unrecorded(x).or(self.events.last(self.links[x as usize].events));
        last.map_or(self.item(x).place, |e| e.time())
    }

    /// When the item was first more than expected.
    pub(crate) fn created(&self, x: u32) -> Option<u64> {
        let item = self.item(x);
        let events = self.links[x as usize].events;
        match self.events.first(events).filter(|_| !events.is_open()) {
            Some(e) => Some(e.time()),
            None => (item.place != 0).then_some(item.place),
        }
    }

    pub(crate) fn past(&self, x: u32, t: u64) -> Past {
        let removal =
            |e: &Event| matches!(e.kind(), Kind::Removed | Kind::Replaced | Kind::Restored);
        let valid = self.valid_at(x, t);
        let (source, bases) = self.support(x, t);
        let removed = match t {
            u64::MAX => self.item(x).removed,
            _ if valid => false,
            _ => self.until(x, t).find(removal).is_some_and(|e| e.kind() != Kind::Restored),
        };
        Past { valid, bases, source, removed }
    }

    /// Whether the item was a source at a time, and how many bases it had.
    fn support(&self, x: u32, t: u64) -> (bool, usize) {
        let item = &self.items[x as usize];
        let bases = self.bases_of[x as usize].len();
        if t == u64::MAX {
            return (item.source, bases);
        }
        if bases + item.source as usize == 1 {
            // Usually, there is only one thing, which the item started with.
            let started = self.created(x).is_some_and(|c| c <= t);
            return (item.source && started, if started { bases } else { 0 });
        }
        self.until(x, t).fold((false, 0), |(source, bases), e| {
            let is_source = matches!(e.kind(), Kind::Source | Kind::BornSource);
            (source || is_source, bases + e.is_basis() as usize)
        })
    }

    /// A basis that a valid item had at a time of the graph, or has at `u64::MAX`, unless it is
    /// a source. Following these
    /// always ends at sources (Lean: `why_ends`).
    pub fn why(&self, x: u32, t: u64) -> Option<&[u32]> {
        let now = self.past(x, t);
        if !now.valid || now.source {
            return None;
        }
        let place = self.place_at(x, t);
        let holds = |&i: &u32| self.valid_at(i, t) && self.place_at(i, t) < place;
        self.bases(x).take(now.bases).find(|b| b.iter().all(holds))
    }

    /// Why an item became void: the input that broke the last basis which it had, and when
    /// that became void. `None` if the item was removed itself. Lean: `cause_is_earlier`.
    pub(crate) fn cause(&self, x: u32, t: u64) -> Option<(u32, u64)> {
        let fell = |x: u32, t: u64| {
            let last = self.flip(x, t)?;
            (last.kind() == Kind::Fell).then_some(last.time())
        };
        let end = fell(x, t)?;
        let now = self.past(x, end);
        if now.removed {
            return None;
        }
        let broke = |b: &[u32]| {
            // The first of its inputs to go. One that was never valid cannot have broken it.
            let gone = b.iter().filter(|&&i| !self.valid_at(i, end));
            let first = gone.map(|&i| (fell(i, end), i)).min()?;
            Some((first.0?, first.1))
        };
        let last = self.bases(x).take(now.bases).filter_map(broke).max()?;
        Some((last.1, last.0))
    }

    /// The bases of an item as they are stored: items, and sets marked with [`SET`].
    pub(crate) fn stored_bases(&self, x: u32) -> &[u32] {
        self.rest.get(&self.bases_of[x as usize])
    }

    /// Place and members of a set.
    pub(crate) fn set(&self, s: u32) -> (u64, &[u32]) {
        (self.sets[s as usize].place, self.rest.get(&self.members[s as usize]))
    }

    /// What a snapshot has to hold of an item, apart from its bases: flags, place and events.
    /// Of what happened until `cut`, only what matters later is kept. `keeps` tells which
    /// bases are.
    pub(crate) fn snapshot(&self, x: u32, cut: u64, keeps: &[bool]) -> (u8, u64, Vec<Event>) {
        let item = &self.items[x as usize];
        let flags = item.valid as u8 | (item.source as u8) << 1 | (item.removed as u8) << 2;
        let mut bases = keeps.iter();
        let mut kept: Vec<Event> = Vec::new();
        let all =
            if self.links[x as usize].events.is_empty() { Vec::new() } else { self.events(x) };
        for (i, &e) in all.iter().enumerate() {
            if !e.is_basis() || *bases.next().unwrap() {
                kept.push(e);
                continue;
            }
            // The first event tells since when there is this version. This one is neutral.
            if i == 0 {
                kept.push(Event::new(e.time(), Kind::Restored));
            }
            if e.kind() == Kind::BornBasis {
                kept.push(Event::new(e.time(), Kind::Rose));
            }
        }
        let old = kept.partition_point(|e| e.time() <= cut);
        let (mut flip, mut place, mut removal) = (false, false, false);
        let mut i = old;
        while i > 0 {
            i -= 1;
            let e = kept[i];
            let needed = match e.kind() {
                _ if i == 0 => true,
                Kind::Basis | Kind::Source | Kind::BornBasis | Kind::BornSource => true,
                Kind::Removed | Kind::Restored => !std::mem::replace(&mut removal, true),
                _ => (e.is_flip() && !flip) | (e.is_place() && !place),
            };
            flip |= e.is_flip();
            place |= e.is_place();
            if !needed {
                kept.remove(i);
            }
        }
        (flags, item.place, kept)
    }

    /// Adds an item from a snapshot. After all of them come sets, bases, and
    /// [`finish`](Self::finish).
    pub(crate) fn load_item(&mut self, flags: u8, place: u64, events: &[Event]) {
        let item = Item {
            place,
            valid: flags & 1 != 0,
            source: flags & 2 != 0,
            removed: flags & 4 != 0,
            ..Item::default()
        };
        let mut link = Links::default();
        // The first events are not stored if they can be told from the item.
        let at_first = |e: &&Event| {
            matches!(e.kind(), Kind::BornBasis | Kind::BornSource | Kind::Basis)
                && e.time() == place
        };
        let mut events = events;
        if events.first().is_some_and(|e| at_first(&e) && e.kind() != Kind::Basis) {
            let later = &events[events.iter().take_while(at_first).count()..];
            let changes = |e: &Event| e.is_place() || e.is_basis() || e.kind() == Kind::Source;
            if !later.iter().any(changes) {
                events = later;
                link.events = if later.is_empty() { Chain::default() } else { Chain::open() };
            }
        }
        events.iter().for_each(|&e| self.events.push(&mut link.events, e));
        self.links.push(link);
        self.bases_of.push(List::default());
        self.new_bit(item.valid);
        self.valid += item.valid as usize;
        self.items.push(item);
    }

    pub(crate) fn load_set(&mut self, place: u64, members: &[u32]) {
        let s = self.sets.len() as u32;
        let list = self.rest.exact(members);
        for &m in members {
            self.lists.push(&mut self.links[m as usize].uses, SET | s);
        }
        self.sets.push(Set { place, ..Set::default() });
        self.members.push(list);
        self.known.insert(hash(members), s);
    }

    pub(crate) fn load_bases(&mut self, x: u32, bases: &[u32]) {
        for &b in bases {
            self.rest.push(&mut self.bases_of[x as usize], b);
            if b & SET != 0 {
                let uses = &mut self.sets[(b ^ SET) as usize].uses;
                uses.push(&mut self.many, &mut self.lists, x);
            } else {
                self.lists.push(&mut self.links[b as usize].uses, x);
            }
        }
    }

    /// Whether numbers in a snapshot stand for something that is there.
    pub(crate) fn has(&self, basis: u32) -> bool {
        if basis & SET != 0 {
            ((basis ^ SET) as usize) < self.sets.len()
        } else {
            (basis as usize) < self.items.len()
        }
    }

    /// Counts what a snapshot leaves out.
    pub(crate) fn finish(&mut self) {
        for s in 0..self.sets.len() {
            let members = self.rest.get(&self.members[s]);
            self.sets[s].missing =
                members.iter().filter(|&&m| !self.items[m as usize].valid).count() as u32;
        }
        for x in 0..self.items.len() {
            let item = self.items[x];
            let bases = self.rest.get(&self.bases_of[x]).iter();
            let holding: Vec<u64> = bases.filter_map(|&b| self.holds(b)).collect();
            let early = holding.iter().filter(|&&p| p < item.place).count();
            if item.valid {
                self.items[x].early = early as u32 + item.source as u32;
                self.items[x].late = early < holding.len();
            }
        }
    }

    /// Later than anything that has happened.
    pub(crate) fn clock(&self) -> u64 {
        self.clock
    }

    /// Updates that took long.
    pub(crate) fn long(&self) -> Vec<(u64, u64)> {
        self.long.iter().copied().chain(self.long_update()).collect()
    }

    pub(crate) fn load_clock(&mut self, clock: u64, long: Vec<(u64, u64)>) {
        (self.clock, self.start, self.long) = (clock, clock, long);
    }

    /// Panics unless every stored number is what it should be. Slow.
    pub fn check(&self) {
        assert!(self.pending.is_none() && self.saved.is_none());
        for (s, set) in self.sets.iter().enumerate() {
            let members = self.rest.get(&self.members[s]);
            let missing = members.iter().filter(|&&m| !self.is_valid(m)).count();
            assert_eq!(set.missing as usize, missing, "missing members of set {s}");
            assert_eq!(set.place, self.latest(members), "place of set {s}");
        }
        assert_eq!(self.valid, self.items.iter().filter(|i| i.valid).count());
        for (x, item) in self.items.iter().enumerate() {
            assert_eq!(self.bits[x / 64] >> (x % 64) & 1 != 0, item.valid, "bit of item {x}");
        }
        for (x, item) in self.items.iter().enumerate() {
            let holding: Vec<u64> =
                self.rest.get(&self.bases_of[x]).iter().filter_map(|&b| self.holds(b)).collect();
            assert_eq!(
                item.valid,
                !item.removed && (item.source || !holding.is_empty()),
                "item {x}"
            );
            assert!(item.valid || item.early == 0, "void item {x} counts bases");
            if item.valid {
                let early =
                    holding.iter().filter(|&&p| p < item.place).count() + item.source as usize;
                assert_eq!(item.early as usize, early, "early bases of item {x}");
                assert!(item.late || early == holding.len() + item.source as usize, "late {x}");
                assert!(early > 0 && item.place < self.clock, "item {x} rests on nothing");
            }
        }
    }
}
