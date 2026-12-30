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

use crate::lists::{List, Lists};
use crate::table::Table;

/// Marks the number of a set, where items and sets are mixed.
const SET: u32 = 1 << 31;

/// Something was asked of the graph that it has no room for.
#[derive(Debug, PartialEq, Eq)]
pub struct Full;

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
    /// Items and sets that it is based on.
    bases: List,
    /// Items based on it alone, and sets that contain it.
    uses: List,
}

#[derive(Clone, Copy, Default)]
struct Set {
    place: u64,
    /// How many of its members are not valid.
    missing: u32,
    members: List,
    /// Items based on it.
    uses: List,
}

/// Items and what they are based on.
pub struct Graph {
    items: Vec<Item>,
    sets: Vec<Set>,
    lists: Lists,
    /// Finds sets by their members.
    known: Table,
    clock: u64,
    valid: usize,
    /// How often a use of an item or set was followed. For measurements.
    pub steps: u64,
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            items: Vec::new(),
            sets: Vec::new(),
            lists: Lists::default(),
            known: Table::new(),
            clock: 1,
            valid: 0,
            steps: 0,
        }
    }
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
            + self.sets.capacity() * size_of::<Set>()
            + self.lists.bytes()
            + self.known.bytes()
    }

    /// Adds an item that is not based on anything yet. It is void.
    pub fn add_item(&mut self) -> Result<u32, Full> {
        let x = u32::try_from(self.items.len()).ok().filter(|&x| x < SET).ok_or(Full)?;
        self.items.push(Item::default());
        Ok(x)
    }

    /// Makes the item a source. Returns what became valid.
    pub fn add_source(&mut self, x: u32) -> Vec<u32> {
        let item = &mut self.items[x as usize];
        if item.source {
            return Vec::new();
        }
        item.source = true;
        if item.valid {
            item.early += 1; // Any place is later than nothing.
        }
        self.rise(vec![x])
    }

    /// Adds a basis: `x` follows from all of `inputs` together, which must not be empty.
    /// Puts `inputs` in order and drops repetitions. Returns what became valid.
    pub fn add_basis(&mut self, x: u32, inputs: &mut Vec<u32>) -> Result<Vec<u32>, Full> {
        inputs.sort_unstable();
        inputs.dedup();
        let basis = match inputs[..] {
            [one] => one,
            _ => SET | self.set(inputs)?,
        };
        if self.lists.get(&self.items[x as usize].bases).contains(&basis) {
            return Ok(Vec::new());
        }
        self.lists.push(&mut self.items[x as usize].bases, basis);
        if basis & SET != 0 {
            self.lists.push(&mut self.sets[(basis ^ SET) as usize].uses, x);
        } else {
            self.lists.push(&mut self.items[basis as usize].uses, x);
        }
        let item = self.items[x as usize];
        if item.valid && self.holds(basis).is_some_and(|place| place < item.place) {
            self.items[x as usize].early += 1;
        }
        Ok(self.rise(vec![x]))
    }

    fn set(&mut self, members: &[u32]) -> Result<u32, Full> {
        let h = hash(members);
        let same = |s: u32| self.lists.get(&self.sets[s as usize].members) == members;
        if let Some(s) = self.known.get(h, same) {
            return Ok(s);
        }
        let s = u32::try_from(self.sets.len()).ok().filter(|&s| s < SET).ok_or(Full)?;
        let list = self.lists.exact(members);
        let mut set = Set { members: list, ..Set::default() };
        for &m in members {
            self.lists.push(&mut self.items[m as usize].uses, SET | s);
            set.missing += !self.items[m as usize].valid as u32;
        }
        if set.missing == 0 {
            set.place = self.tick();
        }
        self.sets.push(set);
        self.known.insert(h, s);
        Ok(s)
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

    /// Takes back the removal of items. Returns what became valid.
    pub fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        let mut back = Vec::new();
        for &x in xs {
            if std::mem::take(&mut self.items[x as usize].removed) {
                back.push(x);
            }
        }
        self.rise(back)
    }

    /// Removes items, whatever they are based on. Returns what became void, including them.
    pub fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        let mut queue = Vec::new();
        for &x in xs {
            let item = &mut self.items[x as usize];
            if !std::mem::replace(&mut item.removed, true) && item.valid {
                item.early = 0;
                queue.push(x);
            }
        }
        let mut down = self.sink(queue);
        if !self.rise(down.clone()).is_empty() {
            down.retain(|&x| !self.items[x as usize].valid);
        }
        down
    }

    /// Voids what has no early basis left, starting from items that may have none. Those
    /// that turn out to have another basis are brought back by [`rise`](Self::rise).
    fn sink(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        let mut down = Vec::new();
        while let Some(x) = queue.pop() {
            let item = &mut self.items[x as usize];
            if !item.valid || item.early != 0 {
                continue;
            }
            item.valid = false;
            self.valid -= 1;
            down.push(x);
            let (place, uses) = (item.place, item.uses);
            self.steps += uses.len() as u64;
            for i in 0..uses.len() {
                let u = self.lists.at(uses, i);
                if u & SET == 0 {
                    self.lose(u, place, &mut queue);
                    continue;
                }
                let set = &mut self.sets[(u ^ SET) as usize];
                set.missing += 1;
                if set.missing == 1 {
                    let (place, uses) = (set.place, set.uses);
                    self.steps += uses.len() as u64;
                    for i in 0..uses.len() {
                        self.lose(self.lists.at(uses, i), place, &mut queue);
                    }
                }
            }
        }
        down
    }

    /// A basis of `y`, with this place, no longer holds. Lean: `count_is_kept`.
    fn lose(&mut self, y: u32, place: u64, queue: &mut Vec<u32>) {
        let item = &mut self.items[y as usize];
        if item.valid && place < item.place && item.early > 0 {
            item.early -= 1;
            if item.early == 0 {
                queue.push(y);
            }
        }
    }

    /// Makes valid what has a basis that holds, starting from items that may have one.
    fn rise(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        let mut up = Vec::new();
        while let Some(x) = queue.pop() {
            let item = self.items[x as usize];
            if item.valid || item.removed {
                continue;
            }
            // Its old place if it has an early basis there, otherwise a new one.
            let (mut any, mut early) = (item.source, item.source as u32);
            for &b in self.lists.get(&item.bases) {
                if let Some(place) = self.holds(b) {
                    any = true;
                    early += (place < item.place) as u32;
                }
            }
            self.steps += item.bases.len() as u64;
            if !any {
                continue;
            }
            let place = if item.place != 0 && early != 0 { item.place } else { self.tick() };
            if place != item.place {
                let holding =
                    self.lists.get(&item.bases).iter().filter(|&&b| self.holds(b).is_some());
                early = item.source as u32 + holding.count() as u32;
            }
            let item = &mut self.items[x as usize];
            (item.valid, item.place, item.early) = (true, place, early);
            up.push(x);
            self.valid += 1;
            let uses = item.uses;
            self.steps += uses.len() as u64;
            for i in 0..uses.len() {
                let u = self.lists.at(uses, i);
                if u & SET == 0 {
                    self.gain(u, place, &mut queue);
                    continue;
                }
                let set = &mut self.sets[(u ^ SET) as usize];
                set.missing -= 1;
                if set.missing == 0 {
                    let set = *set;
                    let members = self.lists.get(&set.members);
                    let last = members.iter().map(|&m| self.items[m as usize].place).max();
                    let mut place = set.place;
                    if last >= Some(place) {
                        place = self.tick();
                        self.sets[(u ^ SET) as usize].place = place;
                    }
                    self.steps += (set.uses.len() + set.members.len()) as u64;
                    for i in 0..set.uses.len() {
                        self.gain(self.lists.at(set.uses, i), place, &mut queue);
                    }
                }
            }
        }
        up
    }

    /// A basis of `y`, with this place, holds again.
    fn gain(&mut self, y: u32, place: u64, queue: &mut Vec<u32>) {
        let item = &mut self.items[y as usize];
        if !item.valid {
            queue.push(y);
        } else if place < item.place {
            item.early += 1;
        }
    }

    /// The bases of an item, each as its inputs.
    pub fn bases(&self, x: u32) -> impl Iterator<Item = &[u32]> + '_ {
        self.lists.get(&self.items[x as usize].bases).iter().map(|b| {
            if b & SET != 0 {
                self.lists.get(&self.sets[(b ^ SET) as usize].members)
            } else {
                std::slice::from_ref(b)
            }
        })
    }

    /// The items that have a basis with `x` in it. One can come up more than once.
    pub fn users(&self, x: u32) -> impl Iterator<Item = u32> + '_ {
        self.lists
            .get(&self.items[x as usize].uses)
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

    /// An early basis of a valid item that is not a source. Following these always ends
    /// at sources (Lean: `why_ends`).
    pub fn why(&self, x: u32) -> Option<&[u32]> {
        let item = &self.items[x as usize];
        let early = |b: &&[u32]| {
            b.iter().all(|&p| {
                let p = &self.items[p as usize];
                p.valid && p.place < item.place
            })
        };
        if !item.valid || item.source {
            None
        } else {
            self.bases(x).find(early)
        }
    }

    /// Panics unless every stored number is what it should be. Slow.
    pub fn check(&self) {
        for (s, set) in self.sets.iter().enumerate() {
            let members = self.lists.get(&set.members);
            let missing = members.iter().filter(|&&m| !self.is_valid(m)).count();
            assert_eq!(set.missing as usize, missing, "missing members of set {s}");
            if missing == 0 {
                assert!(members.iter().all(|&m| self.items[m as usize].place < set.place));
            }
        }
        assert_eq!(self.valid, self.items.iter().filter(|i| i.valid).count());
        for (x, item) in self.items.iter().enumerate() {
            let holding: Vec<u64> =
                self.lists.get(&item.bases).iter().filter_map(|&b| self.holds(b)).collect();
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
