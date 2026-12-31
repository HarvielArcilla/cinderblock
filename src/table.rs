//! A hash table of numbers, for whoever knows what they stand for.

#[derive(Clone, Copy, Default)]
struct Slot {
    hash: u32,
    /// One higher than the number, so that zero is an empty slot.
    id: u32,
}

/// An open hash table that leaves the items to their owner, and stores only the hash
/// and the number of each. Slots are in the order of the hashes, apart from what gets
/// in the way, so the table can grow by any factor without looking at an item.
///
/// It consists of parts that grow one at a time, so no single change takes long.
pub(crate) struct Table(Vec<Part>);

const PARTS: u32 = 256;

impl Table {
    pub fn new() -> Self {
        Table((0..PARTS).map(|_| Part { slots: vec![Slot::default(); 4], len: 0 }).collect())
    }

    pub fn bytes(&self) -> usize {
        self.0.iter().map(|p| p.slots.capacity() * size_of::<Slot>()).sum()
    }

    pub fn get(&self, hash: u32, is: impl Fn(u32) -> bool) -> Option<u32> {
        self.0[(hash % PARTS) as usize].get(hash, is)
    }

    /// Makes room for more items at once.
    pub fn reserve(&mut self, more: usize) {
        for part in &mut self.0 {
            let slots = (part.len + more / PARTS as usize) * 3 / 2;
            if slots > part.slots.len() {
                part.resize(slots);
            }
        }
    }

    /// Hashes in the order of this are in the order of the table.
    pub fn order(hash: u32) -> u32 {
        const { assert!(PARTS == 256) };
        hash.rotate_right(8)
    }

    /// Adds an item that is not there yet.
    pub fn insert(&mut self, hash: u32, id: u32) {
        self.0[(hash % PARTS) as usize].insert(hash, id);
    }

    pub fn remove(&mut self, hash: u32, is: impl Fn(u32) -> bool) -> Option<u32> {
        self.0[(hash % PARTS) as usize].remove(hash, is)
    }
}

struct Part {
    slots: Vec<Slot>,
    len: usize,
}

impl Part {
    /// Where an item would be if nothing were in the way.
    fn home(&self, hash: u32) -> usize {
        ((hash as u64 * self.slots.len() as u64) >> 32) as usize
    }

    fn after(&self, i: usize) -> usize {
        if i + 1 == self.slots.len() {
            0
        } else {
            i + 1
        }
    }

    /// The slot of the item with this hash that `is` the one, or the empty slot where
    /// it belongs.
    fn find(&self, hash: u32, is: impl Fn(u32) -> bool) -> usize {
        let mut i = self.home(hash);
        loop {
            let s = &self.slots[i];
            if s.id == 0 || s.hash == hash && is(s.id - 1) {
                return i;
            }
            i = self.after(i);
        }
    }

    fn get(&self, hash: u32, is: impl Fn(u32) -> bool) -> Option<u32> {
        self.slots[self.find(hash, is)].id.checked_sub(1)
    }

    fn put(&mut self, slot: Slot) {
        let mut i = self.home(slot.hash);
        while self.slots[i].id != 0 {
            i = self.after(i);
        }
        self.slots[i] = slot;
    }

    fn insert(&mut self, hash: u32, id: u32) {
        // Between 60 and 75 percent full.
        if (self.len + 1) * 4 > self.slots.len() * 3 {
            self.resize(self.slots.len() * 5 / 4);
        }
        self.put(Slot { hash, id: id + 1 });
        self.len += 1;
    }

    fn resize(&mut self, size: usize) {
        let old = std::mem::replace(&mut self.slots, vec![Slot::default(); size]);
        old.into_iter().filter(|s| s.id != 0).for_each(|s| self.put(s));
    }

    fn remove(&mut self, hash: u32, is: impl Fn(u32) -> bool) -> Option<u32> {
        let mut hole = self.find(hash, is);
        let id = self.slots[hole].id.checked_sub(1)?;
        self.len -= 1;
        // Pull later slots back over the hole unless that would put them before
        // their home, so that no search ever stops early.
        let n = self.slots.len();
        let mut i = hole;
        loop {
            i = self.after(i);
            let slot = self.slots[i];
            if slot.id == 0 {
                break;
            }
            let back = |from: usize| if from <= i { i - from } else { i + n - from };
            if back(self.home(slot.hash)) >= back(hole) {
                self.slots[hole] = slot;
                hole = i;
            }
        }
        self.slots[hole] = Slot::default();
        Some(id)
    }
}
