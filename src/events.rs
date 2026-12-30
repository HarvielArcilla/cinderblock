//! What happened to each item, and when.
//!
//! All events are in one array in the order in which they happened, so recording one takes a
//! write at its end. Each points to the one before of the same item. Every 16th also has a
//! link further back, with which any time is found in O(log n) steps (Myers, "An applicative
//! random-access stack", 1983).

/// What can happen to an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// It got another basis. The first such event stands for its first basis, and so on.
    Basis,
    /// It became a source.
    Source,
    Removed,
    Restored,
    /// It became valid, at a new place, which is the time of the event.
    Rose,
    /// It became valid at its old place.
    Returned,
    /// It got a new place, and stayed valid.
    Moved,
    /// It became void.
    Fell,
    /// It got its first basis, and became valid at once.
    BornBasis,
    /// It became a source, and valid at once.
    BornSource,
}
const KINDS: [Kind; 10] = {
    use Kind::*;
    [Basis, Source, Removed, Restored, Rose, Returned, Moved, Fell, BornBasis, BornSource]
};

/// An event and its time in one number, so that events sort by time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Event(pub u64);
impl Event {
    pub fn new(time: u64, kind: Kind) -> Event {
        Event(time << 4 | kind as u64)
    }
    pub fn time(self) -> u64 {
        self.0 >> 4
    }
    pub fn kind(self) -> Kind {
        // Numbers from a damaged log are not worth a panic.
        KINDS[(self.0 & 15) as usize % KINDS.len()]
    }
    /// Whether this tells if the item is valid.
    pub fn is_flip(self) -> bool {
        use Kind::*;
        matches!(self.kind(), Rose | Returned | Fell | BornBasis | BornSource)
    }
    /// Whether the time of this is the item's place from then on.
    pub fn is_place(self) -> bool {
        use Kind::*;
        matches!(self.kind(), Rose | Moved | BornBasis | BornSource)
    }
    /// Whether this is about another basis.
    pub fn is_basis(self) -> bool {
        matches!(self.kind(), Kind::Basis | Kind::BornBasis)
    }
}

/// The events of one item.
#[derive(Clone, Copy, Default)]
pub(crate) struct Chain {
    /// One more than the number of the last event, or zero.
    last: u32,
    len: u32,
}
impl Chain {
    pub fn is_empty(self) -> bool {
        self.len == 0
    }
}

const BLOCK: u32 = 16;

#[derive(Default)]
pub(crate) struct Events {
    events: Vec<Event>,
    /// For each, one more than the number of the event before of the same item, or zero.
    before: Vec<u32>,
    /// Events at the end of a block, and where they link to, counted in the same way.
    links: Vec<(u32, u32)>,
}

impl Events {
    fn event(&self, at: u32) -> Event {
        self.events[at as usize - 1]
    }

    fn before(&self, at: u32) -> u32 {
        self.before[at as usize - 1]
    }

    /// The link of an event at the end of a block.
    fn link(&self, at: u32) -> u32 {
        self.links.binary_search_by_key(&at, |l| l.0).map_or(0, |i| self.links[i].1)
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn last(&self, c: Chain) -> Option<Event> {
        (c.last != 0).then(|| self.event(c.last))
    }

    pub fn push(&mut self, c: &mut Chain, event: Event) {
        self.events.push(event);
        self.before.push(c.last);
        c.len += 1;
        // `Graph` makes sure that there is room.
        let at = self.events.len() as u32;
        if c.len.is_multiple_of(BLOCK) {
            self.links.push((at, self.new_link(*c)));
        }
        c.last = at;
    }

    /// Where the end of block number `n` links to: the end of another block, or nothing. In
    /// skew binary numbers, that is `n` without its last digit.
    fn new_link(&self, c: Chain) -> u32 {
        let n = c.len / BLOCK;
        if n == 1 {
            return 0;
        }
        let mut one = c.last;
        for _ in 1..BLOCK {
            one = self.before(one);
        }
        let (mut rest, mut digit) = (n, 1);
        while rest > 0 {
            digit = (1 << (rest + 1).ilog2()) - 1;
            rest -= digit;
        }
        match digit {
            1 => one,
            _ => match self.link(one) {
                0 => 0,
                two => self.link(two),
            },
        }
    }

    /// Changes the last event.
    pub fn replace(&mut self, c: Chain, event: Event) {
        self.events[c.last as usize - 1] = event;
    }

    /// Drops the last event of an item.
    pub fn pop(&mut self, c: &mut Chain) {
        *c = Chain { last: self.before(c.last), len: c.len - 1 };
    }

    /// The events until a time, the last one first.
    pub fn until(&self, c: Chain, t: u64) -> impl Iterator<Item = Event> + '_ {
        let mut at = self.back(c, |e| e.time() > t);
        if at != 0 && self.event(at).time() > t {
            at = self.before(at);
        }
        std::iter::from_fn(move || {
            let event = (at != 0).then(|| self.event(at))?;
            at = self.before(at);
            Some(event)
        })
    }

    /// The first event.
    pub fn first(&self, c: Chain) -> Option<Event> {
        let at = self.back(c, |_| true);
        (at != 0).then(|| self.event(at))
    }

    /// The first event of which `is` holds, if it holds of all from there on. The last event if
    /// it holds of none.
    fn back(&self, c: Chain, is: impl Fn(Event) -> bool) -> u32 {
        let (mut at, mut left) = (c.last, c.len);
        if at == 0 || !is(self.event(at)) {
            return at;
        }
        loop {
            // A link leads to the end of a block as well.
            let link = if left.is_multiple_of(BLOCK) { self.link(at) } else { 0 };
            if link != 0 && is(self.event(link)) {
                (at, left) = (link, 0);
                continue;
            }
            let before = self.before(at);
            if before == 0 || !is(self.event(before)) {
                return at;
            }
            (at, left) = (before, left.wrapping_sub(1));
        }
    }

    pub fn bytes(&self) -> usize {
        8 * self.events.capacity() + 4 * self.before.capacity() + 8 * self.links.capacity()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_any_time_in_few_steps() {
        let mut events = Events::default();
        let mut chains = [Chain::default(); 3];
        let mut plain: Vec<Vec<Event>> = vec![Vec::new(); 3];
        for i in 0..30_000u64 {
            let c = (i * i % 7 % 3) as usize;
            let event = Event::new(3 * i, KINDS[i as usize % 8]);
            events.push(&mut chains[c], event);
            plain[c].push(event);
            if i % 11 == 0 {
                events.pop(&mut chains[c]);
                plain[c].pop();
            }
        }
        for (c, plain) in chains.iter().zip(&plain) {
            assert_eq!(events.first(*c), plain.first().copied());
            for t in (0..90_000).step_by(37) {
                let n = plain.partition_point(|e| e.time() <= t);
                let got: Vec<Event> = events.until(*c, t).take(3).collect();
                assert_eq!(got, plain[..n].iter().rev().take(3).copied().collect::<Vec<_>>());
            }
        }
        // Links are as in the paper: 1 to 0, 2 to 1, 3 to 0, 4 to 3, 5 to 4, 6 to 3, 7 to 0.
        let mut c = Chain::default();
        let mut ends = vec![0];
        for i in 0..7 * BLOCK as u64 {
            events.push(&mut c, Event::new(i, Kind::Basis));
            if c.len.is_multiple_of(BLOCK) {
                let link = events.link(c.last);
                ends.push(c.last);
                let to = [0, 0, 1, 0, 3, 4, 3, 0][ends.len() - 1];
                assert_eq!(link, ends[to]);
            }
        }
    }
}
