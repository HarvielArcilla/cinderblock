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

use crate::events::{Chain, Event, Events, Kind};
use crate::lists::{List, Lists};
use crate::table::Table;

/// Marks the number of a set, where items and sets are mixed.
pub(crate) const SET: u32 = 1 << 31;

/// Times have this many bits for what happens within a millisecond.
const SUB: u32 = 19;
/// Milliseconds from 1970 to 2025. Times start there.
const EPOCH: u64 = 1_735_689_600_000;

/// The graph has no room for a change. Nothing has changed then.
#[derive(Debug, PartialEq, Eq)]
pub struct Full;

/// What every step of an update needs of an item. Four fit into a line of the cache.
#[derive(Clone, Copy, Default)]
struct Item {
    /// When it first became valid, or zero for never.
    place: u64,
    /// How many of its bases are early. Being a source counts as one.
    early: u32,
    valid: bool,
    source: bool,
    /// Taken away by a user. All its bases are ignored.
    removed: bool,
}

/// What is only needed of an item that becomes valid or void.
#[derive(Clone, Copy, Default)]
struct Links {
    /// Items and sets that it is based on.
    bases: List,
    /// Items based on it alone, and sets that contain it.
    uses: List,
    /// What happened to it. Empty for as long as that is only one thing: it got its first
    /// basis or became a source, and was valid at once. `place` says when.
    events: Chain,
}

#[derive(Clone, Copy, Default)]
struct Set {
    /// The latest place of its members.
    place: u64,
    /// How many of its members are not valid.
    missing: u32,
    /// Items based on it.
    uses: List,
}

#[derive(Clone, Copy)]
enum Old {
    Item(u32, Item),
    Set(u32, Set),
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
    lists: Lists,
    /// Finds sets by their members.
    known: Table,
    events: Events,
    /// Later than anything that has happened. Follows real time if that is given.
    clock: u64,
    /// The clock when the current update started.
    start: u64,
    /// First and last time of updates that took more times than a millisecond has.
    long: Vec<(u64, u64)>,
    /// Whether the current update has made items void.
    sank: bool,
    /// What to put back after a dry run, last first.
    undo: Vec<Old>,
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
            known: Table::new(),
            events: Events::default(),
            clock: 1,
            start: 1,
            long: Vec::new(),
            sank: false,
            undo: Vec::new(),
            limit: u32::MAX as usize,
            valid: 0,
            steps: 0,
            brief: 0,
        }
    }
}

/// Records that something happened to an item. Call this before the item changes.
fn note(item: &Item, link: &mut Links, events: &mut Events, event: Event) {
    if link.events.is_empty() && item.place != 0 {
        events.push(&mut link.events, born(item));
    }
    events.push(&mut link.events, event);
}

/// The first event of an item for which none is stored.
fn born(item: &Item) -> Event {
    Event::new(item.place, if item.source { Kind::BornSource } else { Kind::BornBasis })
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
        self.items[x as usize].valid
    }

    /// Whether a user has removed the item.
    pub fn is_removed(&self, x: u32) -> bool {
        self.items[x as usize].removed
    }

    /// Whether the item was added without a basis.
    pub fn is_source(&self, x: u32) -> bool {
        self.items[x as usize].source
    }

    /// Bytes in use for the graph, including spare room.
    pub fn bytes(&self) -> usize {
        self.items.capacity() * size_of::<Item>()
            + self.links.capacity() * size_of::<Links>()
            + self.sets.capacity() * size_of::<Set>()
            + self.members.capacity() * size_of::<List>()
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
        self.sank = false;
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

    /// Makes sure that whatever happens in one update can be recorded, as it cannot stop
    /// halfway. No item gets more than five events.
    pub(crate) fn has_room(&self, numbers: usize) -> Result<(), Full> {
        let events = self.events.len() + 5 * (self.items.len() + 1);
        if events > self.limit || self.lists.len() + numbers > self.limit {
            return Err(Full);
        }
        Ok(())
    }

    fn note(&mut self, x: u32, event: Event) {
        note(&self.items[x as usize], &mut self.links[x as usize], &mut self.events, event);
    }

    /// Adds an item that is not based on anything yet. It is void.
    pub fn add_item(&mut self) -> Result<u32, Full> {
        let x = u32::try_from(self.items.len()).ok().filter(|&x| x < SET).ok_or(Full)?;
        self.items.push(Item::default());
        self.links.push(Links::default());
        Ok(x)
    }

    /// Makes the item a source. Returns what became valid.
    pub fn add_source(&mut self, x: u32) -> Result<Vec<u32>, Full> {
        if self.items[x as usize].source {
            return Ok(Vec::new());
        }
        self.has_room(0)?;
        let first = self.first(x, Kind::Source);
        let item = &mut self.items[x as usize];
        item.source = true;
        if item.valid {
            item.early += 1; // Any place is later than nothing.
        }
        Ok(self.rise_from(x, first))
    }

    /// Adds a basis: `x` follows from all of `inputs` together, which must not be empty.
    /// Puts `inputs` in order and drops repetitions. Returns what became valid.
    pub fn add_basis(&mut self, x: u32, inputs: &mut Vec<u32>) -> Result<Vec<u32>, Full> {
        inputs.sort_unstable();
        inputs.dedup();
        let grow = |x: u32| self.links[x as usize].uses.growth() + 2;
        let numbers = inputs.iter().map(|&i| grow(i)).sum::<usize>()
            + self.links[x as usize].bases.growth()
            + inputs.len();
        let basis = match inputs[..] {
            [one] => one,
            _ => match self.find_set(inputs) {
                Some(s) => {
                    self.has_room(numbers + self.sets[s as usize].uses.growth())?;
                    SET | s
                }
                None => {
                    self.has_room(numbers)?;
                    SET | self.new_set(inputs)?
                }
            },
        };
        self.has_room(numbers)?;
        if self.lists.get(&self.links[x as usize].bases).contains(&basis) {
            return Ok(Vec::new());
        }
        let first = self.first(x, Kind::Basis);
        self.lists.push(&mut self.links[x as usize].bases, basis);
        if basis & SET != 0 {
            self.lists.push(&mut self.sets[(basis ^ SET) as usize].uses, x);
        } else {
            self.lists.push(&mut self.links[basis as usize].uses, x);
        }
        let item = self.items[x as usize];
        if item.valid && self.holds(basis).is_some_and(|place| place < item.place) {
            self.items[x as usize].early += 1;
        }
        Ok(self.rise_from(x, first))
    }

    /// Records a new basis or source. If it is the first thing that happens to the item,
    /// returns it instead, as it need not be recorded if the item becomes valid at once.
    fn first(&mut self, x: u32, kind: Kind) -> Option<Event> {
        let event = Event::new(self.tick(), kind);
        let item = &self.items[x as usize];
        if self.links[x as usize].events.is_empty() && item.place == 0 {
            return Some(event);
        }
        self.note(x, event);
        None
    }

    fn rise_from(&mut self, x: u32, first: Option<Event>) -> Vec<u32> {
        let up = self.rise::<false>(vec![x]);
        if let Some(event) = first.filter(|_| !self.items[x as usize].valid) {
            self.note(x, event);
        }
        up
    }

    fn find_set(&self, members: &[u32]) -> Option<u32> {
        self.known.get(hash(members), |s| self.lists.get(&self.members[s as usize]) == members)
    }

    fn new_set(&mut self, members: &[u32]) -> Result<u32, Full> {
        let s = u32::try_from(self.sets.len()).ok().filter(|&s| s < SET).ok_or(Full)?;
        let list = self.lists.exact(members);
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

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock - 1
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
        Ok(self.take_away(xs))
    }

    /// What [`remove`](Self::remove) would return. Everything is as before afterwards.
    pub fn dry_remove(&mut self, xs: &[u32]) -> Vec<u32> {
        let (clock, valid) = (self.clock, self.valid);
        let down = self.take_away_or_try::<true>(xs);
        for old in std::mem::take(&mut self.undo).into_iter().rev() {
            match old {
                Old::Item(x, item) => self.items[x as usize] = item,
                Old::Set(s, set) => self.sets[s as usize] = set,
            }
        }
        (self.clock, self.valid) = (clock, valid);
        down
    }

    /// [`remove`](Self::remove) as the second part of an update that had room.
    pub(crate) fn take_away(&mut self, xs: &[u32]) -> Vec<u32> {
        self.take_away_or_try::<false>(xs)
    }

    fn take_away_or_try<const DRY: bool>(&mut self, xs: &[u32]) -> Vec<u32> {
        let mut queue = Vec::new();
        for &x in xs {
            if self.items[x as usize].removed {
                continue;
            }
            if DRY {
                self.undo.push(Old::Item(x, self.items[x as usize]));
            } else {
                let event = Event::new(self.tick(), Kind::Removed);
                self.note(x, event);
            }
            let item = &mut self.items[x as usize];
            item.removed = true;
            if item.valid {
                item.early = 0;
                queue.push(x);
            }
        }
        self.sank = true;
        let mut down = self.sink::<DRY>(queue);
        let up = self.rise::<DRY>(down.clone());
        self.brief += up.len() as u64;
        if !up.is_empty() {
            down.retain(|&x| !self.items[x as usize].valid);
        }
        down
    }

    /// Takes back the removal of items. Returns what became valid.
    pub fn restore(&mut self, xs: &[u32]) -> Result<Vec<u32>, Full> {
        self.has_room(0)?;
        Ok(self.bring_back(xs))
    }

    /// [`restore`](Self::restore) as the second part of an update that had room.
    pub(crate) fn bring_back(&mut self, xs: &[u32]) -> Vec<u32> {
        let mut back = Vec::new();
        for &x in xs {
            if self.items[x as usize].removed {
                let event = Event::new(self.tick(), Kind::Restored);
                self.note(x, event);
                self.items[x as usize].removed = false;
                back.push(x);
            }
        }
        self.rise::<false>(back)
    }

    /// Voids what has no early basis left, starting from items that may have none. Those
    /// that turn out to have another basis are brought back by [`rise`](Self::rise). With
    /// `DRY`, what changes is kept in `undo`, and nothing is recorded.
    fn sink<const DRY: bool>(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        let Graph { items, links, sets, lists, events, undo, clock, valid, steps, .. } = self;
        /// A basis of `y`, with this place, no longer holds. Lean: `count_is_kept`.
        #[inline(always)]
        fn lose<const DRY: bool>(
            items: &mut [Item],
            undo: &mut Vec<Old>,
            queue: &mut Vec<u32>,
            y: u32,
            place: u64,
        ) {
            let item = &mut items[y as usize];
            if item.valid && place < item.place && item.early > 0 {
                if DRY {
                    undo.push(Old::Item(y, *item));
                }
                item.early -= 1;
                if item.early == 0 {
                    queue.push(y);
                }
            }
        }
        let mut down = Vec::new();
        while let Some(x) = queue.pop() {
            let item = &mut items[x as usize];
            if !item.valid || item.early != 0 {
                continue;
            }
            let link = &mut links[x as usize];
            if DRY {
                undo.push(Old::Item(x, *item));
            } else {
                note(item, link, events, Event::new(*clock, Kind::Fell));
                *clock += 1;
            }
            item.valid = false;
            *valid -= 1;
            down.push(x);
            let place = item.place;
            let uses = lists.get(&link.uses);
            *steps += uses.len() as u64;
            for &u in uses {
                if u & SET == 0 {
                    lose::<DRY>(items, undo, &mut queue, u, place);
                    continue;
                }
                let set = &mut sets[(u ^ SET) as usize];
                if DRY {
                    undo.push(Old::Set(u ^ SET, *set));
                }
                set.missing += 1;
                if set.missing == 1 {
                    let uses = lists.get(&set.uses);
                    *steps += uses.len() as u64;
                    for &y in uses {
                        lose::<DRY>(items, undo, &mut queue, y, set.place);
                    }
                }
            }
        }
        down
    }

    /// Makes valid what has a basis that holds, starting from items that may have one. First
    /// come, first served: so places are close to the least number of steps from sources, and
    /// fewer bases are late than in other orders.
    fn rise<const DRY: bool>(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        let mut up = Vec::new();
        let mut next = 0;
        while next < queue.len() {
            let x = queue[next];
            next += 1;
            let item = self.items[x as usize];
            if item.valid || item.removed {
                continue;
            }
            let bases = self.lists.get(&self.links[x as usize].bases);
            self.steps += bases.len() as u64;
            let (mut holding, mut early) = (item.source as u32, item.source as u32);
            for &b in bases {
                if let Some(place) = self.holds(b) {
                    holding += 1;
                    early += (place < item.place) as u32;
                }
            }
            if holding == 0 {
                continue;
            }
            // Its old place if it has an early basis there, otherwise a new one.
            let new = item.place == 0 || early == 0;
            let place = if new { self.tick() } else { item.place };
            if DRY {
                self.undo.push(Old::Item(x, item));
            } else {
                self.note_rise(x, place);
            }
            let early = if new { holding } else { early };
            self.items[x as usize] = Item { valid: true, place, early, ..item };
            up.push(x);
            self.valid += 1;
            let Graph { items, links, sets, lists, undo, steps, .. } = self;
            // A basis of `y`, with this place, holds again.
            let mut gain = |undo: &mut Vec<Old>, y: u32, place: u64| {
                let item = &mut items[y as usize];
                if !item.valid {
                    queue.push(y);
                } else if place < item.place {
                    if DRY {
                        undo.push(Old::Item(y, *item));
                    }
                    item.early += 1;
                }
            };
            let uses = lists.get(&links[x as usize].uses);
            *steps += uses.len() as u64;
            for &u in uses {
                if u & SET == 0 {
                    gain(undo, u, place);
                    continue;
                }
                let set = &mut sets[(u ^ SET) as usize];
                if DRY {
                    undo.push(Old::Set(u ^ SET, *set));
                }
                set.missing -= 1;
                set.place = set.place.max(place); // Places never go back.
                if set.missing == 0 {
                    let uses = lists.get(&set.uses);
                    *steps += uses.len() as u64;
                    uses.iter().for_each(|&y| gain(undo, y, set.place));
                }
            }
        }
        up
    }

    /// Lean: `places_change_only_on_rise`.
    fn note_rise(&mut self, x: u32, place: u64) {
        let (item, link) = (&self.items[x as usize], &mut self.links[x as usize]);
        if link.events.is_empty() && item.place == 0 {
            return;
        }
        let new = place != item.place;
        let brief = |e: Event| e.kind() == Kind::Fell && e.time() >= self.start;
        if self.sank && self.events.last(link.events).is_some_and(brief) {
            // It was only void during this update, which nobody has seen.
            if new {
                self.events.replace(link.events, Event::new(place, Kind::Moved));
            } else {
                self.events.pop(&mut link.events);
            }
            return;
        }
        let event = match new {
            true => Event::new(place, Kind::Rose),
            false => Event::new(self.tick(), Kind::Returned),
        };
        self.note(x, event);
    }

    /// The bases of an item, each as its inputs.
    pub fn bases(&self, x: u32) -> impl Iterator<Item = &[u32]> + '_ {
        self.lists.get(&self.links[x as usize].bases).iter().map(|b| {
            if b & SET != 0 {
                self.lists.get(&self.members[(b ^ SET) as usize])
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
                    self.lists.get(&self.sets[(u ^ SET) as usize].uses)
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
        let (item, events) = (&self.items[x as usize], self.links[x as usize].events);
        let none = events.is_empty() && item.place != 0 && item.place <= t;
        self.events.until(events, t).chain(none.then(|| born(item)))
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
        match self.items[x as usize].place {
            place if place <= t => place,
            _ => self.until(x, t).find(|e| e.is_place()).map_or(0, |e| e.time()),
        }
    }

    /// When something last happened to the item.
    pub(crate) fn last_change(&self, x: u32) -> u64 {
        let item = &self.items[x as usize];
        self.events.last(self.links[x as usize].events).map_or(item.place, |e| e.time())
    }

    /// When the item was first more than expected.
    pub(crate) fn created(&self, x: u32) -> Option<u64> {
        let item = &self.items[x as usize];
        match self.events.first(self.links[x as usize].events) {
            Some(e) => Some(e.time()),
            None => (item.place != 0).then_some(item.place),
        }
    }

    pub(crate) fn past(&self, x: u32, t: u64) -> Past {
        let removal = |e: &Event| matches!(e.kind(), Kind::Removed | Kind::Restored);
        let valid = self.valid_at(x, t);
        let (source, bases) = self.support(x, t);
        let removed = match t {
            u64::MAX => self.items[x as usize].removed,
            _ if valid => false,
            _ => self.until(x, t).find(removal).is_some_and(|e| e.kind() == Kind::Removed),
        };
        Past { valid, bases, source, removed }
    }

    /// Whether the item was a source at a time, and how many bases it had.
    fn support(&self, x: u32, t: u64) -> (bool, usize) {
        let item = &self.items[x as usize];
        let bases = self.links[x as usize].bases.len();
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
        self.lists.get(&self.links[x as usize].bases)
    }

    /// Place and members of a set.
    pub(crate) fn set(&self, s: u32) -> (u64, &[u32]) {
        (self.sets[s as usize].place, self.lists.get(&self.members[s as usize]))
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
        events.iter().for_each(|&e| self.events.push(&mut link.events, e));
        self.links.push(link);
        self.valid += item.valid as usize;
        self.items.push(item);
    }

    pub(crate) fn load_set(&mut self, place: u64, members: &[u32]) {
        let s = self.sets.len() as u32;
        let list = self.lists.exact(members);
        for &m in members {
            self.lists.push(&mut self.links[m as usize].uses, SET | s);
        }
        self.sets.push(Set { place, ..Set::default() });
        self.members.push(list);
        self.known.insert(hash(members), s);
    }

    pub(crate) fn load_bases(&mut self, x: u32, bases: &[u32]) {
        for &b in bases {
            self.lists.push(&mut self.links[x as usize].bases, b);
            let uses = if b & SET != 0 {
                &mut self.sets[(b ^ SET) as usize].uses
            } else {
                &mut self.links[b as usize].uses
            };
            self.lists.push(uses, x);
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
            let members = self.lists.get(&self.members[s]);
            self.sets[s].missing =
                members.iter().filter(|&&m| !self.items[m as usize].valid).count() as u32;
        }
        for x in 0..self.items.len() {
            let item = self.items[x];
            let early = |&&b: &&u32| self.holds(b).is_some_and(|p| p < item.place);
            let n = self.lists.get(&self.links[x].bases).iter().filter(early).count() as u32;
            self.items[x].early = if item.valid { n + item.source as u32 } else { 0 };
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
        for (s, set) in self.sets.iter().enumerate() {
            let members = self.lists.get(&self.members[s]);
            let missing = members.iter().filter(|&&m| !self.is_valid(m)).count();
            assert_eq!(set.missing as usize, missing, "missing members of set {s}");
            assert_eq!(set.place, self.latest(members), "place of set {s}");
        }
        assert_eq!(self.valid, self.items.iter().filter(|i| i.valid).count());
        for (x, item) in self.items.iter().enumerate() {
            let holding: Vec<u64> = self
                .lists
                .get(&self.links[x].bases)
                .iter()
                .filter_map(|&b| self.holds(b))
                .collect();
            assert_eq!(
                item.valid,
                !item.removed && (item.source || !holding.is_empty()),
                "item {x}"
            );
            if item.valid {
                let early =
                    holding.iter().filter(|&&p| p < item.place).count() + item.source as usize;
                assert_eq!(item.early as usize, early, "early bases of item {x}");
                assert!(early > 0 && item.place < self.clock, "item {x} rests on nothing");
            }
        }
    }
}
