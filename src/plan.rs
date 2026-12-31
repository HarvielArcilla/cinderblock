//! Large updates, made beside the graph on many cores. `proofs/Cinderblock/Rounds.lean`.
//!
//! A plan holds only what differs from the graph. It is made in rounds. In each one, all items
//! whose turn it is are handled at once, on as many cores as there are. The plan reads the graph
//! as it was when the plan began, so other changes can go on. Then
//! [`repair`](Plan::repair) looks at what these have touched.
//!
//! The graph is not locked for a whole plan, but only for a few items at a time. See [`Host`].

use crate::graph::{Graph, Item, Outcome, Request, SET, SOURCE};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// Gives access to the graph for a short time.
pub(crate) trait Host: Sync {
    fn read<R>(&self, f: impl FnOnce(&Graph) -> R) -> R;
}
impl Host for Graph {
    fn read<R>(&self, f: impl FnOnce(&Graph) -> R) -> R {
        f(self)
    }
}

/// An item as it was, and the lengths of its lists.
pub(crate) struct Then {
    pub item: Item,
    pub uses: usize,
    pub bases: usize,
}
pub(crate) struct ThenSet {
    pub missing: u32,
    pub place: u64,
    pub uses: usize,
}

/// What has changed in the graph since some moment, as it was then.
pub(crate) struct Saved {
    /// Items and sets at that moment.
    pub len: (usize, usize),
    /// Which items and sets are saved, as one bit for each.
    bits: [Vec<u64>; 2],
    pub items: HashMap<u32, Then>,
    pub sets: HashMap<u32, ThenSet>,
}

impl Saved {
    pub fn new(items: usize, sets: usize) -> Saved {
        let bits = [vec![0; items / 64 + 1], vec![0; sets / 64 + 1]];
        Saved { len: (items, sets), bits, items: HashMap::new(), sets: HashMap::new() }
    }

    #[inline(always)]
    pub fn has_item(&self, x: u32) -> bool {
        self.bits[0][x as usize / 64] >> (x % 64) & 1 != 0
    }

    #[inline(always)]
    pub fn has_set(&self, s: u32) -> bool {
        self.bits[1][s as usize / 64] >> (s % 64) & 1 != 0
    }

    /// The first one counts.
    pub fn item(&mut self, x: u32, item: Item, uses: usize, bases: usize) {
        if (x as usize) < self.len.0 && !self.has_item(x) {
            self.bits[0][x as usize / 64] |= 1 << (x % 64);
            self.items.insert(x, Then { item, uses, bases });
        }
    }

    pub fn set(&mut self, s: u32, missing: u32, place: u64, uses: usize) {
        if (s as usize) < self.len.1 && !self.has_set(s) {
            self.bits[1][s as usize / 64] |= 1 << (s % 64);
            self.sets.insert(s, ThenSet { missing, place, uses });
        }
    }

    /// How much [`Plan::repair`] has to look at.
    pub fn touched(&self) -> usize {
        self.items.len() + self.sets.len()
    }
}

/// Places that a plan gives start here, as its time is not known yet. They are later than all
/// others.
const LATER: u64 = 1 << 62;

// What a plan says about an item.
const DOWN: u32 = 1 << 30;
/// Valid again at its old place.
const SAME: u32 = 2 << 30;
/// Valid at a new place.
const NEW: u32 = 3 << 30;
const KIND: u32 = 3 << 30;
/// It may have a basis that holds, but is not early.
const LATE: u32 = 1 << 29;
/// Copied to the graph.
const DONE: u32 = 1 << 28;
/// It is valid in the graph as well, and was only void for a moment.
const BRIEF: u32 = 1 << 27;

/// Uses that are followed without a break. Longer lists are shared between cores.
const PART: usize = if cfg!(test) { 3 } else { 4096 };
/// Items that a core takes at a time.
const GRAIN: usize = if cfg!(test) { 2 } else { 64 };
/// Fewer items than this are not worth waking other cores.
const FEW: usize = if cfg!(test) { 2 } else { 256 };

/// What a plan says about an item.
#[derive(Default)]
struct Cell {
    /// See [`KIND`].
    word: AtomicU32,
    /// When it became so, counted from the start of the plan.
    when: AtomicU32,
    /// By how much the number of early bases is lower than in the graph.
    lost: AtomicU32,
    /// The last [`Job::looks`] in which it was looked at.
    seen: AtomicU32,
}

#[derive(Default)]
struct SetCell {
    /// By how much the number of missing members is higher.
    gone: AtomicU32,
    /// One more than the time of the latest new place among the members, or zero. `u32::MAX` once
    /// the set was copied.
    top: AtomicU32,
}

const PAGE: usize = 256;

/// An array that only takes memory where it is used.
struct Pages<T>(Vec<OnceLock<Box<[T]>>>);
impl<T: Default> Pages<T> {
    fn grow(&mut self, len: usize) {
        self.0.resize_with(len.div_ceil(PAGE).max(self.0.len()), OnceLock::new);
    }

    #[inline(always)]
    fn get(&self, i: u32) -> Option<&T> {
        self.0.get(i as usize / PAGE)?.get().map(|p| &p[i as usize % PAGE])
    }

    /// Makes room for it if needed.
    #[inline(always)]
    fn at(&self, i: u32) -> &T {
        let new = || (0..PAGE).map(|_| T::default()).collect();
        &self.0[i as usize / PAGE].get_or_init(new)[i as usize % PAGE]
    }
}

struct Arrays {
    items: Pages<Cell>,
    sets: Pages<SetCell>,
}
impl Default for Arrays {
    fn default() -> Arrays {
        Arrays { items: Pages(Vec::new()), sets: Pages(Vec::new()) }
    }
}

impl Arrays {
    #[inline(always)]
    fn word(&self, x: u32) -> u32 {
        self.items.get(x).map_or(0, |c| c.word.load(Acquire))
    }

    #[inline(always)]
    fn valid(&self, x: u32, item: &Item) -> bool {
        match self.word(x) & KIND {
            0 => item.valid(),
            DOWN => false,
            _ => true,
        }
    }

    #[inline(always)]
    fn place(&self, x: u32, item: &Item) -> u64 {
        match self.items.get(x) {
            Some(c) if c.word.load(Acquire) & KIND == NEW => LATER + c.when.load(Acquire) as u64,
            _ => item.place(),
        }
    }

    /// Whether a set is there as a whole, and its place.
    fn set(&self, s: u32, (missing, place): (u32, u64)) -> (bool, u64) {
        let Some(c) = self.sets.get(s) else { return (missing == 0, place) };
        let place = match c.top.load(Acquire) {
            0 => place,
            top => LATER + top as u64 - 1,
        };
        (missing.wrapping_add(c.gone.load(Acquire)) == 0, place)
    }

    fn holds(&self, g: &Graph, b: u32) -> Option<u64> {
        if b == SOURCE {
            return Some(0);
        }
        if b & SET != 0 {
            let (whole, place) = self.set(b ^ SET, g.then_set(b ^ SET));
            return whole.then_some(place);
        }
        let item = g.then_item(b);
        self.valid(b, &item).then(|| self.place(b, &item))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Tells what uses the items that they are void.
    Fall,
    /// Looks for a basis of each item that holds.
    Look,
    /// Tells what uses the items that they are valid.
    Gain,
}

/// Some uses of an item or a set.
#[derive(Clone, Copy)]
struct Part {
    of: u32,
    from: usize,
    to: usize,
}

/// Work that several cores share.
struct Job {
    kind: Kind,
    arrays: Arrays,
    /// The time.
    now: u32,
    /// Counts the times that items were looked at.
    looks: u32,
    /// An item that has another basis, which is not in the graph yet.
    new: Option<(u32, u32)>,
    removed: Arc<HashSet<u32>>,
    back: Arc<HashSet<u32>>,
    /// The places that some of `items` had until now.
    were: Arc<HashMap<u32, u64>>,
    items: Vec<u32>,
    /// If there are any, these are handled in place of `items`.
    parts: Vec<Part>,
    next: AtomicUsize,
}

/// What one core found out.
#[derive(Default)]
struct Found {
    next: Vec<u32>,
    parts: Vec<Part>,
    /// Items and sets that the plan now says something about.
    touched: Vec<u32>,
    /// Items that became void, and may have another basis.
    late: Vec<u32>,
    /// Items that became void after they had got a new place, and that place.
    were: Vec<(u32, u64)>,
    /// Items that can become valid, what to say about them, and how many early bases fewer.
    round: Vec<(u32, u32, u32)>,
    fell: i64,
    steps: u64,
}

impl Job {
    fn work<H: Host>(&self, host: &H) -> Found {
        let mut found = Found::default();
        let n = if self.parts.is_empty() { self.items.len() } else { self.parts.len() };
        let grain = if self.parts.is_empty() { GRAIN } else { 1 };
        loop {
            let from = self.next.fetch_add(grain, Relaxed);
            if from >= n {
                return found;
            }
            let (mut i, to) = (from, (from + grain).min(n));
            while i < to {
                host.read(|g| {
                    // No longer than for one part, so that nobody has to wait for long.
                    let enough = found.steps + PART as u64;
                    while i < to && found.steps < enough {
                        self.one(g, i, &mut found);
                        i += 1;
                    }
                });
            }
        }
    }

    fn one(&self, g: &Graph, i: usize, found: &mut Found) {
        match self.kind {
            _ if !self.parts.is_empty() => self.part(g, self.parts[i], found),
            Kind::Look => self.look(g, self.items[i], found),
            _ => {
                let of = self.items[i];
                let to = g.then_uses(of).len();
                self.part(g, Part { of, from: 0, to }, found);
            }
        }
    }

    fn part(&self, g: &Graph, part: Part, found: &mut Found) {
        let Part { of, from, to } = part;
        if to - from > PART {
            let parts = (from..to).step_by(PART);
            found.parts.extend(parts.map(|from| Part { of, from, to: to.min(from + PART) }));
            return;
        }
        found.steps += (to - from) as u64;
        let enough = found.steps + PART as u64;
        let a = &self.arrays;
        if of & SET != 0 {
            let place = a.set(of ^ SET, g.then_set(of ^ SET)).1;
            for &y in &g.then_set_uses(of ^ SET)[from..to] {
                self.tell(g, y, place, found);
            }
            return;
        }
        let place = match self.were.is_empty() {
            true => None,
            false => self.were.get(&of).copied(),
        };
        let place = place.unwrap_or_else(|| a.place(of, &g.then_item(of)));
        for &u in &g.then_uses(of)[from..to] {
            if u & SET == 0 {
                self.tell(g, u, place, found);
                continue;
            }
            let s = u ^ SET;
            let missing = g.then_set(s).0;
            let SetCell { gone, top } = a.sets.at(s);
            let (old, flips) = if self.kind == Kind::Fall {
                let old = gone.fetch_add(1, AcqRel);
                (old, missing.wrapping_add(old) == 0)
            } else {
                if place >= LATER {
                    top.fetch_max((place - LATER) as u32 + 1, AcqRel);
                }
                let old = gone.fetch_sub(1, AcqRel);
                (old, missing.wrapping_add(old) == 1)
            };
            if old == 0 {
                found.touched.push(u);
            }
            if flips {
                let part = Part { of: u, from: 0, to: g.then_set_uses(s).len() };
                if found.steps < enough {
                    self.part(g, part, found);
                } else {
                    found.parts.push(part);
                }
            }
        }
    }

    /// A basis of `y`, with this place, no longer holds, or holds again.
    #[inline(always)]
    fn tell(&self, g: &Graph, y: u32, place: u64, found: &mut Found) {
        let a = &self.arrays;
        let item = g.then_item(y);
        if !a.valid(y, &item) {
            if self.kind == Kind::Gain && !self.is_removed(y, &item) {
                let Cell { word, lost, .. } = a.items.at(y);
                let first = match place < item.place() {
                    true => lost.fetch_sub(1, AcqRel) == item.early(),
                    false => word.fetch_or(LATE, AcqRel) & LATE == 0,
                };
                if first {
                    found.next.push(y);
                }
            }
            return;
        }
        let Cell { word, lost, .. } = a.items.at(y);
        let early = place < a.place(y, &item);
        let old = match (self.kind, early) {
            (Kind::Fall, true) => {
                let old = lost.fetch_add(1, AcqRel);
                if old.wrapping_add(1) == item.early() {
                    a.fall(y, &item, self.now + 1, found);
                }
                old
            }
            (Kind::Fall, false) => return,
            (_, true) => lost.fetch_sub(1, AcqRel),
            (_, false) => word.fetch_or(LATE, AcqRel) & (LATE | KIND),
        };
        if old == 0 {
            found.touched.push(y);
        }
    }

    fn is_removed(&self, x: u32, item: &Item) -> bool {
        self.removed.contains(&x) || item.removed() && !self.back.contains(&x)
    }

    fn look(&self, g: &Graph, x: u32, found: &mut Found) {
        let a = &self.arrays;
        let item = g.then_item(x);
        if a.valid(x, &item)
            || self.is_removed(x, &item)
            || a.items.at(x).seen.swap(self.looks, AcqRel) == self.looks
        {
            return;
        }
        let brief = if item.valid() { BRIEF } else { 0 };
        let cell = a.items.at(x);
        let lost = cell.lost.load(Acquire);
        if lost != item.early() {
            // It has got back an early basis. Lean: `count_is_kept_on_return`.
            let late = if item.late() { LATE } else { cell.word.load(Acquire) & LATE };
            found.round.push((x, SAME | late | brief, lost));
            return;
        }
        let (holding, early) = a.count(g, x, item.place(), self.new, found);
        if holding > 0 {
            // Its old place if it has an early basis there, otherwise a new one.
            let new = item.place() == 0 || early == 0;
            let early = if new { holding } else { early };
            let late = if holding == early { 0 } else { LATE };
            let word = if new { NEW } else { SAME } | late | brief;
            found.round.push((x, word, item.early().wrapping_sub(early)));
        }
    }
}

impl Arrays {
    /// How many bases of an item hold, and how many of them are early.
    fn count(
        &self,
        g: &Graph,
        x: u32,
        place: u64,
        new: Option<(u32, u32)>,
        found: &mut Found,
    ) -> (u32, u32) {
        let bases = g.then_bases(x);
        found.steps += bases.len() as u64;
        let source = g.then_item(x).source() as u32;
        let (mut holding, mut early) = (source, source);
        let new = new.filter(|n| n.0 == x).map(|n| n.1);
        for b in bases.iter().copied().chain(new) {
            if let Some(p) = self.holds(g, b) {
                holding += 1;
                early += (p < place) as u32;
            }
        }
        (holding, early)
    }

    /// The item is void from this time on.
    fn fall(&self, y: u32, item: &Item, now: u32, found: &mut Found) {
        // One that is only valid in the plan is void as before.
        let cell = self.items.at(y);
        let when = cell.when.swap(now, AcqRel);
        let old = cell.word.swap(if item.valid() { DOWN } else { 0 }, AcqRel);
        if old & KIND == NEW {
            found.were.push((y, LATER + when as u64));
        }
        if item.late() || old & LATE != 0 {
            found.late.push(y);
        }
        found.next.push(y);
        found.fell += 1;
    }
}

/// Hands jobs to cores that wait for them.
struct Team {
    slot: Mutex<Slot>,
    wake: Condvar,
    done: Condvar,
}
#[derive(Default)]
struct Slot {
    number: u64,
    job: Option<Arc<Job>>,
    running: usize,
    found: Vec<Found>,
    over: bool,
}

/// Tells the team when a core is done, also if it panics.
struct Running<'a>(&'a Team, Option<Found>);
impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut slot = self.0.slot.lock().unwrap_or_else(|e| e.into_inner());
        slot.running -= 1;
        slot.found.extend(self.1.take());
        self.0.done.notify_one();
    }
}
struct Over<'a>(&'a Team);
impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.slot.lock().unwrap_or_else(|e| e.into_inner()).over = true;
        self.0.wake.notify_all();
    }
}

impl Team {
    fn wait<H: Host>(&self, host: &H) {
        let mut last = 0;
        loop {
            let mut slot = self.slot.lock().unwrap();
            while slot.number == last && !slot.over {
                slot = self.wake.wait(slot).unwrap();
            }
            if slot.over {
                return;
            }
            last = slot.number;
            let job = slot.job.clone().unwrap();
            drop(slot);
            let mut running = Running(self, None);
            running.1 = Some(job.work(host));
            drop(job); // Before the others hear of it, as the job must be free then.
        }
    }

    fn run<H: Host>(&self, job: Job, host: &H, others: usize) -> (Job, Vec<Found>) {
        let job = Arc::new(job);
        {
            let mut slot = self.slot.lock().unwrap();
            slot.number += 1;
            slot.job = Some(job.clone());
            slot.running = others;
        }
        self.wake.notify_all();
        let mine = job.work(host);
        let mut slot = self.slot.lock().unwrap();
        while slot.running > 0 {
            slot = self.done.wait(slot).unwrap();
        }
        slot.job = None;
        let mut found = std::mem::take(&mut slot.found);
        assert_eq!(found.len(), others, "a thread has failed");
        found.push(mine);
        (Arc::into_inner(job).unwrap(), found)
    }
}

/// A large update. First it is made, then [attached](Graph::attach) to the graph, and then copied.
pub(crate) struct Plan {
    pub request: Request<'static>,
    /// When the plan began, once it has taken effect.
    pub start: u64,
    /// The first place that it gives.
    pub start_place: u64,
    /// The time from there on. Items that become void in the same round do so at the same time.
    /// Those that get a new place get a time each.
    pub now: u32,
    looks: u32,
    repaired: bool,
    /// How many items more are valid.
    pub more: i64,
    pub steps: u64,
    arrays: Arrays,
    removed: Arc<HashSet<u32>>,
    back: Arc<HashSet<u32>>,
    were: Arc<HashMap<u32, u64>>,
    /// Everything that became void or valid at some point. Can have repetitions.
    down: Vec<u32>,
    up: Vec<u32>,
    touched: Vec<u32>,
}

/// Where a plan is being made.
struct Site<'a, H> {
    host: &'a H,
    team: Option<(&'a Team, usize)>,
}

/// Whether an item already has a basis.
fn known(g: &Graph, x: u32, basis: u32) -> bool {
    match basis {
        SOURCE => g.then_item(x).source(),
        _ => g.then_bases(x).contains(&basis),
    }
}

impl Plan {
    /// A plan for the graph as it is now, or as it was when [`Graph::save`] was called.
    pub fn new(host: &impl Host, request: &Request) -> Plan {
        let (items, sets) = host.read(|g| g.then_len());
        let mut arrays = Arrays::default();
        arrays.items.grow(items);
        arrays.sets.grow(sets);
        assert!(request.new.len() <= 1, "a plan can only have one new basis");
        let new = request.new.iter().copied().filter(|&(x, b)| !host.read(|g| known(g, x, b)));
        let request = Request {
            take: request.take.to_vec().into(),
            back: request.back.to_vec().into(),
            new: new.collect::<Vec<_>>().into(),
            replaced: request.replaced,
        };
        Plan {
            removed: Arc::new(request.take.iter().copied().collect()),
            back: Arc::new(request.back.iter().copied().collect()),
            were: Arc::default(),
            request,
            start: 0,
            start_place: 0,
            now: 0,
            looks: 0,
            repaired: false,
            more: 0,
            steps: 0,
            arrays,
            down: Vec::new(),
            up: Vec::new(),
            touched: Vec::new(),
        }
    }

    fn new_basis(&self) -> Option<(u32, u32)> {
        self.request.new.first().copied()
    }

    /// Makes the plan, on so many cores.
    pub fn run<H: Host>(&mut self, host: &H, threads: usize) {
        let team = Team { slot: Mutex::default(), wake: Condvar::new(), done: Condvar::new() };
        std::thread::scope(|scope| {
            let _over = Over(&team);
            for _ in 1..threads {
                scope.spawn(|| team.wait(host));
            }
            let site = Site { host, team: (threads > 1).then_some((&team, threads - 1)) };
            let look = self.request.back.iter().copied().chain(self.new_basis().map(|n| n.0));
            self.settle(&site, self.request.take.to_vec(), look.collect());
        });
    }

    /// Voids what has to go, starting from `take`, and brings back what has another basis.
    /// Lean: `sinkRounds`, `riseRounds`.
    fn settle<H: Host>(&mut self, site: &Site<H>, take: Vec<u32>, mut look: Vec<u32>) {
        let mut found = Found::default();
        for part in take.chunks(PART) {
            site.host.read(|g| {
                for &x in part {
                    let item = g.then_item(x);
                    if self.arrays.valid(x, &item) {
                        self.arrays.fall(x, &item, self.now, &mut found);
                    }
                }
            });
        }
        let removed = self.removed.clone();
        found.late.retain(|x| !removed.contains(x));
        let mut items = self.merge(vec![found], &mut look);
        while !items.is_empty() {
            self.down.extend(&items);
            let found = self.job(site, Kind::Fall, items);
            self.lower(site);
            self.now += 1;
            items = self.merge(found, &mut look);
        }
        loop {
            self.rise(site, std::mem::take(&mut look));
            // The new basis is not in the lists of its inputs, so nothing leads from them to it.
            let Some((x, _)) = self.new_basis() else { return };
            let again = site.host.read(|g| {
                let item = g.then_item(x);
                let mut found = Found::default();
                if !self.arrays.valid(x, &item) {
                    let count = self.arrays.count(g, x, 0, self.new_basis(), &mut found);
                    let removed = item.removed() && !self.back.contains(&x);
                    return count.0 > 0 && !removed;
                }
                self.recount(g, x, &item, &mut found);
                self.touched.push(x);
                false
            });
            if !again {
                return;
            }
            look.push(x);
        }
    }

    fn rise<H: Host>(&mut self, site: &Site<H>, mut look: Vec<u32>) {
        while !look.is_empty() {
            self.looks += 1;
            let found = self.job(site, Kind::Look, look);
            let mut items = Vec::new();
            let back = self.now;
            for f in &found {
                for &(x, word, lost) in &f.round {
                    let cell = self.arrays.items.at(x);
                    cell.word.store(word, Release);
                    cell.lost.store(lost, Release);
                    // Each new place is another one. All that return to their places do so at once.
                    if word & KIND == NEW {
                        self.now += 1;
                    }
                    cell.when.store(if word & KIND == NEW { self.now } else { back }, Release);
                    items.push(x);
                }
            }
            self.merge(found, &mut Vec::new());
            if items.is_empty() {
                return;
            }
            self.now += 1;
            self.more += items.len() as i64;
            self.up.extend(&items);
            let found = self.job(site, Kind::Gain, items);
            look = self.merge(found, &mut Vec::new());
        }
    }

    /// Runs a job, and further ones for long lists.
    fn job<H: Host>(&mut self, site: &Site<H>, kind: Kind, items: Vec<u32>) -> Vec<Found> {
        assert!(self.now < u32::MAX / 2, "more time than can be counted");
        let mut all = Vec::new();
        let mut parts = Vec::new();
        let mut items = Some(items);
        while items.is_some() || !parts.is_empty() {
            let job = Job {
                kind,
                arrays: std::mem::take(&mut self.arrays),
                now: self.now,
                looks: self.looks,
                new: self.new_basis(),
                removed: self.removed.clone(),
                back: self.back.clone(),
                were: self.were.clone(),
                items: items.take().unwrap_or_default(),
                parts: std::mem::take(&mut parts),
                next: AtomicUsize::new(0),
            };
            let much = job.items.len() > FEW || job.parts.len() > 1;
            let (job, mut found) = match site.team {
                Some((team, others)) if much => team.run(job, site.host, others),
                _ => {
                    let found = job.work(site.host);
                    (job, vec![found])
                }
            };
            self.arrays = job.arrays;
            found.iter_mut().for_each(|f| parts.append(&mut f.parts));
            all.append(&mut found);
        }
        all
    }

    /// Members of sets have fallen back to an earlier place, and all uses have been told. This only
    /// happens in [`repair`](Self::repair).
    fn lower<H: Host>(&mut self, site: &Site<H>) {
        for &x in std::mem::take(&mut self.were).keys() {
            site.host.read(|g| {
                for &u in g.then_uses(x).iter().filter(|&u| u & SET != 0) {
                    self.arrays.sets.at(u ^ SET).top.store(self.top(g, u ^ SET), Release);
                }
            });
        }
    }

    fn top(&self, g: &Graph, s: u32) -> u32 {
        let cells = g.members(s).iter().filter_map(|&m| self.arrays.items.get(m));
        let new = cells.filter(|c| c.word.load(Acquire) & KIND == NEW);
        new.map(|c| c.when.load(Acquire) + 1).max().unwrap_or(0)
    }

    /// Returns the items of the next round.
    fn merge(&mut self, found: Vec<Found>, look: &mut Vec<u32>) -> Vec<u32> {
        let mut next = Vec::new();
        for mut f in found {
            match next.is_empty() {
                true => next = f.next,
                false => next.append(&mut f.next),
            }
            self.touched.append(&mut f.touched);
            if !f.were.is_empty() {
                Arc::make_mut(&mut self.were).extend(f.were);
            }
            look.append(&mut f.late);
            self.more -= f.fell;
            self.steps += f.steps;
        }
        next
    }

    /// Counts early bases from scratch. Returns how many there are.
    fn recount(&self, g: &Graph, x: u32, item: &Item, found: &mut Found) -> u32 {
        let place = self.arrays.place(x, item);
        let (holding, early) = self.arrays.count(g, x, place, self.new_basis(), found);
        let cell = self.arrays.items.at(x);
        cell.lost.store(item.early().wrapping_sub(early), Release);
        if holding != early {
            cell.word.fetch_or(LATE, AcqRel);
        }
        early
    }

    /// Adapts the plan to all changes since `old` began, so that it is a plan for the graph as it is
    /// now, or as it was when `old` ended. Lean: `repair_is_exact`.
    pub fn repair<H: Host>(&mut self, host: &H, old: &Saved) {
        self.repaired = true;
        let site = Site { host, team: None };
        let (items, sets) = host.read(|g| g.then_len());
        self.arrays.items.grow(items);
        self.arrays.sets.grow(sets);
        if let Some((x, basis)) = self.new_basis() {
            if host.read(|g| known(g, x, basis)) {
                self.request.new = Cow::default();
            }
        }
        let new_items = old.len.0 as u32..items as u32;
        let changed: Vec<u32> = old.items.keys().copied().chain(new_items).collect();
        let mut look_at: HashSet<u32> = changed.iter().copied().collect();
        look_at.extend(self.new_basis().map(|n| n.0));
        // What the plan says about items that have changed.
        let mut moved = Vec::new();
        for part in changed.chunks(GRAIN) {
            host.read(|g| {
                for &x in part {
                    let before = old.items.get(&x).map_or(Item::default(), |t| t.item);
                    let now = g.then_item(x);
                    let a = &self.arrays;
                    let was = (a.valid(x, &before), a.place(x, &before));
                    let raised = matches!(a.word(x) & KIND, SAME | NEW);
                    if !now.valid() || raised && !before.valid() {
                        a.items.at(x).word.store(0, Release);
                        a.items.at(x).lost.store(0, Release);
                    }
                    let is = (a.valid(x, &now), a.place(x, &now));
                    self.more += is.0 as i64 - now.valid() as i64;
                    self.more -= was.0 as i64 - before.valid() as i64;
                    if was != is {
                        moved.push(x);
                    }
                }
            });
        }
        // The sets that these are in.
        let mut in_sets: HashSet<u32> = old.sets.keys().copied().collect();
        in_sets.extend(old.len.1 as u32..sets as u32);
        for x in moved {
            host.read(|g| {
                for &u in g.then_uses(x) {
                    if u & SET != 0 {
                        in_sets.insert(u ^ SET);
                    } else {
                        look_at.insert(u);
                    }
                }
            });
        }
        for s in in_sets {
            host.read(|g| {
                let (missing, place) = g.then_set(s);
                let then = old.sets.get(&s).map_or((missing, place), |t| (t.missing, t.place));
                let a = &self.arrays;
                let was = a.set(s, then);
                let void = |&&m: &&u32| !a.valid(m, &g.then_item(m));
                let void = g.members(s).iter().filter(void).count() as u32;
                a.sets.at(s).gone.store(void.wrapping_sub(missing), Release);
                a.sets.at(s).top.store(self.top(g, s), Release);
                self.touched.push(s | SET);
                let is = a.set(s, (missing, place));
                if was != is && (was.0 || is.0) {
                    look_at.extend(g.then_set_uses(s));
                }
            });
        }
        // What rests on all of these.
        let (mut take, mut look, mut found) = (Vec::new(), Vec::new(), Found::default());
        let all: Vec<u32> = look_at.into_iter().collect();
        for part in all.chunks(GRAIN) {
            host.read(|g| {
                for &x in part {
                    let item = g.then_item(x);
                    if !self.arrays.valid(x, &item) {
                        // It counts no early bases until all of them are looked at.
                        let cell = self.arrays.items.at(x);
                        cell.lost.store(item.early(), Release);
                        cell.word.fetch_and(!LATE, AcqRel);
                        look.push(x);
                    } else if self.removed.contains(&x)
                        || self.recount(g, x, &item, &mut found) == 0
                    {
                        take.push(x);
                    }
                }
            });
        }
        self.touched.extend(all);
        self.steps += found.steps;
        self.settle(&site, take, look);
    }

    // After the plan has taken effect.

    /// Whether an item will be valid.
    pub fn is_valid(&self, g: &Graph, x: u32) -> bool {
        self.arrays.valid(x, &g.then_item(x))
    }

    /// The items that became void, and those that became valid.
    pub fn outcome(&self) -> Outcome {
        let mut out = Outcome::default();
        let kind = |x: u32| self.arrays.word(x) & KIND;
        if !self.repaired && self.up.is_empty() {
            out.void = self.down.iter().copied().filter(|&x| kind(x) == DOWN).collect();
            return out;
        }
        // After a repair, an item can have gone down and up more than once.
        let mut seen = HashSet::new();
        let mut once = |x: u32| !self.repaired || seen.insert(x);
        let down = self.down.iter().copied();
        out.void = down.filter(|&x| kind(x) == DOWN && once(x)).collect();
        let raised = |w: u32| matches!(w & KIND, SAME | NEW) && w & BRIEF == 0;
        let up = self.up.iter().copied().filter(|&x| raised(self.arrays.word(x)));
        out.valid = up.filter(|&x| once(x)).collect();
        out
    }

    /// All items and sets that may differ from the graph, in parts to copy at a time.
    pub fn parts(&self) -> impl Iterator<Item = &[u32]> {
        [&self.down, &self.up, &self.touched].into_iter().flat_map(|l| l.chunks(1024))
    }

    /// An item that is `item` in the graph, whether the plan made it valid at some point, and the
    /// time of that or of its end. `None` if the plan does not change it, or was copied.
    #[inline(always)]
    pub fn item(&self, x: u32, item: Item) -> Option<(Item, bool, u64)> {
        let cell = self.arrays.items.get(x)?;
        let (w, lost) = (cell.word.load(Acquire), cell.lost.load(Acquire));
        if w & DONE != 0 || w | lost == 0 {
            return None;
        }
        let when = cell.when.load(Acquire) as u64;
        let time = self.start + when;
        let early = item.early().wrapping_sub(lost);
        // One that became valid was looked at as a whole.
        let late = w & LATE != 0 || w & KIND == 0 && item.late();
        Some(match w & KIND {
            0 => (item.with(item.valid(), item.place(), early, late), false, 0),
            DOWN => (item.with(false, item.place(), 0, item.late()), false, time),
            SAME => (item.with(true, item.place(), early, late), true, time),
            _ => (item.with(true, self.start_place + when, early, late), true, time),
        })
    }

    pub fn copied(&self, x: u32) {
        self.arrays.items.at(x).word.fetch_or(DONE, AcqRel);
    }

    /// Missing members and place of a set, if they differ from these.
    pub fn set(&self, s: u32, missing: u32, place: u64) -> Option<(u32, u64)> {
        let cell = self.arrays.sets.get(s)?;
        let (top, gone) = (cell.top.load(Acquire), cell.gone.load(Acquire));
        if top == u32::MAX || top | gone == 0 {
            return None;
        }
        let place = if top == 0 { place } else { self.start_place + top as u64 - 1 };
        Some((missing.wrapping_add(gone), place))
    }

    pub fn copied_set(&self, s: u32) {
        self.arrays.sets.at(s).top.store(u32::MAX, Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::RwLock;

    struct Random(u64);
    impl Random {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as usize % n
        }
    }

    /// Some change. Bases can be on anything if `loops`, otherwise only on earlier items.
    fn change(r: &mut Random, g: &mut Graph, loops: bool) -> Request<'static> {
        let n = g.len();
        let some = |r: &mut Random, k: usize| -> Vec<u32> {
            (0..1 + r.below(k)).map(|_| r.below(n) as u32).collect()
        };
        match r.below(12) {
            0..5 => {
                let x = r.below(n) as u32;
                let most = if loops { n } else { x as usize };
                let mut inputs: Vec<u32> =
                    (0..r.below(4)).map(|_| r.below(most.max(1)) as u32).collect();
                let new = match inputs.is_empty() || most == 0 {
                    true => SOURCE,
                    false => g.basis(x, &mut inputs).unwrap(),
                };
                Request { new: vec![(x, new)].into(), back: vec![x].into(), ..Request::default() }
            }
            5..9 => Request { take: some(r, 3).into(), ..Request::default() },
            _ => Request { back: some(r, 6).into(), ..Request::default() },
        }
    }

    fn sorted(mut l: Vec<u32>) -> Vec<u32> {
        l.sort_unstable();
        l
    }

    /// Plans on several cores do the same as direct updates.
    #[test]
    fn plans_and_direct_updates_are_twins() {
        for seed in 1..200u64 {
            let mut r = Random(seed);
            let (mut a, mut b) = (Graph::default(), Graph::default());
            let n = 5 + seed as usize / 2;
            for g in [&mut a, &mut b] {
                (0..n).for_each(|_| _ = g.add_item().unwrap());
            }
            (a.small, b.small, b.threads) = (u64::MAX, 0, 1 + seed as usize % 3);
            for step in 0..200 {
                a.begin(step);
                b.begin(step);
                let before = (r.0, a.clock());
                let q = change(&mut r, &mut a, seed % 2 == 0);
                assert_eq!(q, change(&mut Random(before.0), &mut b, seed % 2 == 0));
                if step % 3 == 0 {
                    let dry = (a.try_dry(&q).unwrap(), sorted(b.dry_remove(&q.take)));
                    if q.back.is_empty() {
                        assert_eq!(sorted(dry.0.void), dry.1);
                    }
                    assert_eq!(a.clock(), before.1);
                }
                let (x, y) = (a.update(&q), b.update(&q));
                assert_eq!(sorted(x.void), sorted(y.void), "seed {seed}, step {step}");
                assert_eq!(sorted(x.valid), sorted(y.valid), "seed {seed}, step {step}");
                a.check();
                b.check();
                assert_eq!(a.valid(), b.valid());
                for x in 0..n as u32 {
                    assert_eq!(a.is_valid(x), b.is_valid(x), "seed {seed}, step {step}, {x}");
                }
            }
        }
    }

    /// What follows from the sources, computed from scratch.
    fn truth(g: &Graph) -> Vec<bool> {
        let mut valid = vec![false; g.len()];
        loop {
            let mut more = false;
            for x in 0..g.len() as u32 {
                let holds =
                    g.is_source(x) || g.bases(x).any(|b| b.iter().all(|&i| valid[i as usize]));
                if !valid[x as usize] && !g.is_removed(x) && holds {
                    (valid[x as usize], more) = (true, true);
                }
            }
            if !more {
                return valid;
            }
        }
    }

    /// Changes the graph every now and then while it is being read.
    struct Busy {
        graph: RwLock<Graph>,
        random: Mutex<Random>,
        loops: bool,
    }
    impl Busy {
        fn disturb(&self) {
            let mut r = self.random.lock().unwrap();
            let mut g = self.graph.write().unwrap();
            if r.below(3) == 0 && g.len() < 150 {
                g.add_item().unwrap();
            }
            g.begin(0);
            let q = change(&mut r, &mut g, self.loops);
            let before: Vec<bool> = (0..g.len() as u32).map(|x| g.is_valid(x)).collect();
            let out = g.try_update(&q).unwrap();
            let now = truth(&g);
            for x in 0..g.len() as u32 {
                assert_eq!(g.is_valid(x), now[x as usize]);
                let change = (before[x as usize], now[x as usize]);
                assert_eq!(out.void.contains(&x), change == (true, false));
                assert_eq!(out.valid.contains(&x), change == (false, true));
            }
        }
    }
    impl Host for Busy {
        fn read<R>(&self, f: impl FnOnce(&Graph) -> R) -> R {
            let now = self.random.lock().unwrap().below(6) == 0;
            if now {
                self.disturb();
            }
            f(&self.graph.read().unwrap())
        }
    }

    /// Other changes come at any moment: while a plan is made, repaired and copied.
    #[test]
    fn plans_bear_other_changes() {
        for seed in 1..1500u64 {
            let mut r = Random(seed);
            let mut g = Graph::default();
            (0..5 + seed as usize % 60).for_each(|_| _ = g.add_item().unwrap());
            g.small = u64::MAX;
            let loops = seed % 2 == 0;
            for _ in 0..80 {
                g.begin(0);
                let q = change(&mut r, &mut g, loops);
                g.update(&q);
            }
            let random = Mutex::new(Random(seed * 7919));
            let busy = Busy { graph: RwLock::new(g), random, loops };
            for _ in 0..6 {
                let q = change(&mut r, &mut busy.graph.write().unwrap(), loops);
                busy.graph.write().unwrap().save();
                let mut plan = Plan::new(&busy, &q);
                plan.run(&busy, 1 + seed as usize % 3);
                for _ in 0..r.below(3) {
                    let old = busy.graph.write().unwrap().save().unwrap();
                    plan.repair(&busy, &old);
                }
                let plan = {
                    let mut g = busy.graph.write().unwrap();
                    if let Some(old) = g.saved.take() {
                        plan.repair(&*g, &old);
                    }
                    let before: Vec<bool> = (0..g.len() as u32).map(|x| g.is_valid(x)).collect();
                    g.begin(0);
                    let plan = g.attach(plan);
                    let now = truth(&g);
                    let out = plan.outcome();
                    for x in 0..g.len() as u32 {
                        assert_eq!(g.is_valid(x), now[x as usize], "seed {seed}, {x}");
                        let change = (before[x as usize], now[x as usize]);
                        assert_eq!(out.void.contains(&x), change == (true, false));
                        assert_eq!(out.valid.contains(&x), change == (false, true));
                    }
                    plan
                };
                // Copied one by one, with changes in between.
                for part in plan.parts().flat_map(|p| p.chunks(1)) {
                    if r.below(4) == 0 {
                        busy.disturb();
                    }
                    let mut g = busy.graph.write().unwrap();
                    let seen: Vec<_> =
                        (0..g.len() as u32).map(|x| (g.is_valid(x), g.events(x))).collect();
                    g.copy(part);
                    let still: Vec<_> =
                        (0..g.len() as u32).map(|x| (g.is_valid(x), g.events(x))).collect();
                    assert_eq!(seen, still);
                }
                let mut g = busy.graph.write().unwrap();
                g.detach();
                g.check();
                for x in 0..g.len() as u32 {
                    let times: Vec<u64> = g.events(x).iter().map(|e| e.time()).collect();
                    assert!(times.is_sorted(), "seed {seed}, {x}: {:?}", g.events(x));
                }
            }
        }
    }
}
