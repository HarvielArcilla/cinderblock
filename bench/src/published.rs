//! Published algorithms for the same problem, written for this benchmark on plain arrays.
//! They work on given bases, and so do not have to match rules, which is much of the work
//! of the systems they come from. They keep no history.
//!
//! - Delete/Rederive (Gupta, Mumick, Subrahmanian 1993): voids all that loses any basis, and
//!   then brings back what has another one. Here with a count of missing inputs per basis.
//! - Backward/Forward (Motik et al. 2015): before it voids an item, it looks for another
//!   proof of it, backward from the item.
//! - Rounds: keeps for each item the first round of a computation from scratch in which it
//!   appears, as counting for recursive rules does (Motik et al. 2019), with the updates of
//!   Ramalingam and Reps (1996).
use crate::stores::Store;
use crate::world::World;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// Lists of numbers that are mostly known from the start.
#[derive(Default)]
struct Lists {
    start: Vec<u32>,
    all: Vec<u32>,
    more: HashMap<u32, Vec<u32>>,
}
impl Lists {
    fn new(n: usize, pairs: &[(u32, u32)]) -> Lists {
        let mut start = vec![0; n + 1];
        pairs.iter().for_each(|p| start[p.0 as usize + 1] += 1);
        (0..n).for_each(|i| start[i + 1] += start[i]);
        let (mut at, mut all) = (start.clone(), vec![0; pairs.len()]);
        for &(a, b) in pairs {
            all[at[a as usize] as usize] = b;
            at[a as usize] += 1;
        }
        Lists { start, all, more: HashMap::new() }
    }
    fn get(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        let i = i as usize;
        let first = match i + 1 < self.start.len() {
            true => &self.all[self.start[i] as usize..self.start[i + 1] as usize],
            false => &[],
        };
        let more = if self.more.is_empty() { None } else { self.more.get(&(i as u32)) };
        first.iter().chain(more.into_iter().flatten()).copied()
    }
    fn push(&mut self, i: u32, value: u32) {
        self.more.entry(i).or_default().push(value);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Way {
    DeleteRederive,
    BackwardForward,
    Rounds,
}

pub struct Published {
    way: Way,
    valid: Vec<bool>,
    source: Vec<bool>,
    removed: Vec<bool>,
    /// The item of each basis, and how many of its inputs are void.
    item: Vec<u32>,
    missing: Vec<u32>,
    bases: Lists,
    inputs: Lists,
    uses: Lists,
    /// The round of each item, for `Rounds`.
    round: Vec<u32>,
    /// In which update an item was checked and proved, and how many inputs of a basis were.
    checked: Vec<u32>,
    proved: Vec<u32>,
    found: Vec<(u32, u32)>,
    now: u32,
}
const NEVER: u32 = u32::MAX;

impl Published {
    pub fn new(way: Way) -> Self {
        Published {
            way,
            valid: vec![],
            source: vec![],
            removed: vec![],
            item: vec![],
            missing: vec![],
            bases: Lists::default(),
            inputs: Lists::default(),
            uses: Lists::default(),
            round: vec![],
            checked: vec![],
            proved: vec![],
            found: vec![],
            now: 0,
        }
    }

    fn holds(&self, x: u32) -> bool {
        !self.removed[x as usize]
            && (self.source[x as usize] || self.bases.get(x).any(|b| self.missing[b as usize] == 0))
    }

    fn rise(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        let mut up = Vec::new();
        while let Some(x) = queue.pop() {
            if self.valid[x as usize] || !self.holds(x) {
                continue;
            }
            self.valid[x as usize] = true;
            up.push(x);
            for b in self.uses.get(x) {
                self.missing[b as usize] -= 1;
                if self.missing[b as usize] == 0 && !self.valid[self.item[b as usize] as usize] {
                    queue.push(self.item[b as usize]);
                }
            }
        }
        up
    }

    /// Voids an item and gives everything that loses a basis to `lost`.
    fn drop(&mut self, x: u32, lost: &mut Vec<u32>) {
        self.valid[x as usize] = false;
        for b in self.uses.get(x) {
            self.missing[b as usize] += 1;
            if self.missing[b as usize] == 1 && self.valid[self.item[b as usize] as usize] {
                lost.push(self.item[b as usize]);
            }
        }
    }

    fn delete_rederive(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        let mut down = Vec::new();
        while let Some(x) = queue.pop() {
            if self.valid[x as usize] {
                self.drop(x, &mut queue);
                down.push(x);
            }
        }
        self.rise(down.clone());
        down.retain(|&x| !self.valid[x as usize]);
        down
    }

    fn backward_forward(&mut self, mut queue: Vec<u32>) -> Vec<u32> {
        self.now += 1;
        let mut down = Vec::new();
        while let Some(x) = queue.pop() {
            if self.valid[x as usize] && !self.check(x) {
                self.drop(x, &mut queue);
                down.push(x);
            }
        }
        down
    }

    /// Whether an item can be proved. Remembers for this update what it finds out.
    fn check(&mut self, x: u32) -> bool {
        let now = self.now;
        // Items to look at, with the bases that are left to try.
        let mut stack: Vec<(u32, Vec<u32>)> = Vec::new();
        self.visit(x, &mut stack);
        // All that was visited is searched to the end, as later checks rely on it.
        while let Some((y, bases)) = stack.last_mut() {
            if self.proved[*y as usize] == now {
                stack.pop();
                continue;
            }
            let Some(b) = bases.pop() else {
                stack.pop();
                continue;
            };
            if self.missing[b as usize] == 0 {
                let inputs: Vec<u32> = self.inputs.get(b).collect();
                for i in inputs {
                    self.visit(i, &mut stack);
                }
            }
        }
        self.proved[x as usize] == now
    }

    fn visit(&mut self, x: u32, stack: &mut Vec<(u32, Vec<u32>)>) {
        let now = self.now;
        if self.checked[x as usize] == now {
            return;
        }
        self.checked[x as usize] = now;
        if self.removed[x as usize] {
            return;
        }
        let ready = |s: &Self, b: u32| {
            s.found[b as usize].0 == now
                && s.found[b as usize].1 as usize == s.inputs.get(b).count()
        };
        if self.source[x as usize] || self.bases.get(x).any(|b| ready(self, b)) {
            // Forward, to all that was checked.
            let mut queue = vec![x];
            self.proved[x as usize] = now;
            while let Some(y) = queue.pop() {
                for b in self.uses.get(y) {
                    let found = &mut self.found[b as usize];
                    *found = if found.0 == now { (now, found.1 + 1) } else { (now, 1) };
                    let z = self.item[b as usize];
                    if self.checked[z as usize] == now
                        && self.proved[z as usize] != now
                        && !self.removed[z as usize]
                        && ready(self, b)
                    {
                        self.proved[z as usize] = now;
                        queue.push(z);
                    }
                }
            }
        } else {
            stack.push((x, self.bases.get(x).collect()));
        }
    }

    /// The first round in which an item appears, given those of all others.
    fn first_round(&self, x: u32) -> u32 {
        if self.removed[x as usize] {
            return NEVER;
        }
        if self.source[x as usize] {
            return 0;
        }
        let round = |b: u32| self.inputs.get(b).map(|i| self.round[i as usize]).max().unwrap_or(0);
        self.bases.get(x).map(round).min().unwrap_or(NEVER).saturating_add(1)
    }

    fn rounds_down(&mut self, queue: Vec<u32>) -> Vec<u32> {
        let mut heap: BinaryHeap<Reverse<(u32, u32)>> =
            queue.iter().map(|&x| Reverse((self.round[x as usize], x))).collect();
        let mut hit = Vec::new();
        while let Some(Reverse((r, x))) = heap.pop() {
            if self.round[x as usize] != r || r == NEVER || self.first_round(x) == r {
                continue;
            }
            self.round[x as usize] = NEVER;
            hit.push(x);
            for b in self.uses.get(x) {
                let y = self.item[b as usize];
                if self.round[y as usize] != NEVER && self.round[y as usize] > r {
                    heap.push(Reverse((self.round[y as usize], y)));
                }
            }
        }
        self.rounds_up(&hit);
        hit.retain(|&x| self.round[x as usize] == NEVER);
        hit
    }

    /// Lowers rounds, starting from some items. Returns what became valid.
    fn rounds_up(&mut self, from: &[u32]) -> Vec<u32> {
        let mut heap: BinaryHeap<Reverse<(u32, u32)>> = from
            .iter()
            .map(|&x| Reverse((self.first_round(x), x)))
            .filter(|e| e.0 .0 != NEVER)
            .collect();
        let mut up = Vec::new();
        while let Some(Reverse((r, x))) = heap.pop() {
            if r >= self.round[x as usize] {
                continue;
            }
            if self.round[x as usize] == NEVER {
                up.push(x);
            }
            self.round[x as usize] = r;
            for b in self.uses.get(x) {
                let y = self.item[b as usize];
                if self.round[y as usize] > r + 1 && !self.removed[y as usize] {
                    let last = self.inputs.get(b).map(|i| self.round[i as usize]).max().unwrap();
                    if last != NEVER && last + 1 < self.round[y as usize] {
                        heap.push(Reverse((last + 1, y)));
                    }
                }
            }
        }
        up
    }
}

impl Store for Published {
    fn name(&self) -> &'static str {
        match self.way {
            Way::DeleteRederive => "Delete/Rederive",
            Way::BackwardForward => "Backward/Forward",
            Way::Rounds => "Rounds",
        }
    }
    fn load(&mut self, w: &World) {
        let n = w.items;
        (self.valid, self.source, self.removed) = (vec![false; n], vec![false; n], vec![false; n]);
        (self.checked, self.proved, self.round) = (vec![0; n], vec![0; n], vec![NEVER; n]);
        let (mut bases, mut inputs, mut uses) = (vec![], vec![], vec![]);
        for (x, list) in &w.bases {
            if list.is_empty() {
                self.source[*x as usize] = true;
                continue;
            }
            let b = self.item.len() as u32;
            self.item.push(*x);
            self.missing.push(list.len() as u32);
            bases.push((*x, b));
            for &i in list {
                inputs.push((b, i));
                uses.push((i, b));
            }
        }
        self.found = vec![(0, 0); self.item.len()];
        self.bases = Lists::new(n, &bases);
        self.inputs = Lists::new(self.item.len(), &inputs);
        self.uses = Lists::new(n, &uses);
        let sources = (0..n as u32).filter(|&x| self.source[x as usize]).collect::<Vec<_>>();
        if self.way == Way::Rounds {
            self.rounds_up(&sources);
        } else {
            self.rise(sources);
        }
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        if x as usize == self.valid.len() {
            self.valid.push(false);
            self.source.push(false);
            self.removed.push(false);
            self.checked.push(0);
            self.proved.push(0);
            self.round.push(NEVER);
        }
        if inputs.is_empty() {
            self.source[x as usize] = true;
        } else {
            let b = self.item.len() as u32;
            self.item.push(x);
            self.found.push((0, 0));
            self.missing.push(inputs.iter().filter(|&&i| !self.valid[i as usize]).count() as u32);
            self.bases.push(x, b);
            for &i in inputs {
                self.inputs.push(b, i);
                self.uses.push(i, b);
            }
        }
        if self.way == Way::Rounds {
            self.rounds_up(&[x])
        } else {
            self.rise(vec![x])
        }
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        xs.iter().for_each(|&x| self.removed[x as usize] = true);
        match self.way {
            Way::DeleteRederive => self.delete_rederive(xs.to_vec()),
            Way::BackwardForward => self.backward_forward(xs.to_vec()),
            Way::Rounds => self.rounds_down(xs.to_vec()),
        }
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        xs.iter().for_each(|&x| self.removed[x as usize] = false);
        if self.way == Way::Rounds {
            self.rounds_up(xs)
        } else {
            self.rise(xs.to_vec())
        }
    }
    fn valid(&mut self, x: u32) -> bool {
        match self.way {
            Way::Rounds => self.round[x as usize] != NEVER,
            _ => self.valid[x as usize],
        }
    }
}
