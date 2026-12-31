//! Many short lists of numbers in one array.

/// A list in [`Lists`]. A single number is stored right here.
#[derive(Clone, Copy, Default)]
pub(crate) struct List {
    at: u32,
    len: u32,
}

impl List {
    pub fn len(self) -> usize {
        self.len as usize
    }

    /// Numbers that one more may take.
    pub fn growth(self) -> usize {
        match self.len {
            0 => 0,
            1 => size(0),
            n => class(n).map_or(0, |c| size(c + 1)),
        }
    }
}

/// Sizes of places: 2, 3, 4, 6, 8, 12, 16 and so on.
fn size(class: usize) -> usize {
    (2 + class % 2) << (class / 2)
}

/// The class of places that a list of this length fills, if there is one.
fn class(len: u32) -> Option<usize> {
    let zeros = len.trailing_zeros() as usize;
    match len >> zeros {
        1 => Some(2 * (zeros - 1)),
        3 => Some(2 * zeros + 1),
        _ => None,
    }
}

/// The class of the smallest places that a list of this length, more than one, fits into.
fn fits(len: u32) -> usize {
    let low = 2 * ((len as usize).ilog2() as usize - 1);
    (low..).find(|&c| size(c) >= len as usize).unwrap()
}

/// Each list is in a place with some room to spare, and moves when that is used up. The old place
/// is given to another list.
struct Free([Vec<u32>; 64]);
impl Default for Free {
    fn default() -> Free {
        Free(std::array::from_fn(|_| Vec::new()))
    }
}

#[derive(Default)]
pub(crate) struct Lists {
    pool: Vec<u32>,
    /// Places that are free, by class.
    free: Free,
}

impl Lists {
    pub fn get<'a>(&'a self, list: &'a List) -> &'a [u32] {
        match list.len {
            1 => std::slice::from_ref(&list.at),
            n => &self.pool[list.at as usize..][..n as usize],
        }
    }

    /// The number at `i`. For when the lists cannot stay borrowed.
    pub fn at(&self, list: List, i: usize) -> u32 {
        if list.len == 1 {
            list.at
        } else {
            self.pool[list.at as usize + i]
        }
    }

    /// Numbers in use, including what is free again. Whoever adds to a list makes sure that
    /// this stays below 2^32.
    pub fn len(&self) -> usize {
        self.pool.len()
    }

    fn room(&mut self, class: usize) -> u32 {
        self.free.0[class].pop().unwrap_or_else(|| {
            let at = self.pool.len();
            self.pool.resize(at + size(class), 0);
            at as u32
        })
    }

    pub fn push(&mut self, list: &mut List, value: u32) {
        match list.len {
            0 => list.at = value,
            1 => {
                let at = self.room(0);
                self.pool[at as usize] = list.at;
                self.pool[at as usize + 1] = value;
                list.at = at;
            }
            n => {
                if let Some(class) = class(n) {
                    let at = self.room(class + 1);
                    let old = list.at as usize;
                    self.pool.copy_within(old..old + n as usize, at as usize);
                    self.free.0[class].push(list.at);
                    list.at = at;
                }
                self.pool[(list.at + n) as usize] = value;
            }
        }
        list.len += 1;
    }

    /// Makes a list longer by `more` numbers at once, which are to be [`put`](Self::put) there.
    /// Returns where the first of them is.
    pub fn extend(&mut self, list: &mut List, more: usize) -> usize {
        let (old, len) = (*list, list.len() + more);
        list.len = len as u32;
        if len < 2 || old.len > 1 && fits(old.len) == fits(list.len) {
            return old.len();
        }
        list.at = self.room(fits(list.len));
        match old.len {
            0 => {}
            1 => self.pool[list.at as usize] = old.at,
            n => {
                let from = old.at as usize;
                self.pool.copy_within(from..from + n as usize, list.at as usize);
                self.free.0[fits(n)].push(old.at);
            }
        }
        old.len()
    }

    /// Writes the number at `i`.
    pub fn put(&mut self, list: &mut List, i: usize, value: u32) {
        match list.len {
            1 => list.at = value,
            _ => self.pool[list.at as usize + i] = value,
        }
    }

    /// Drops the last number.
    pub fn pop(&mut self, list: &mut List) {
        list.len -= 1;
        if list.len == 0 {
            list.at = 0;
        } else if list.len == 1 {
            let at = list.at;
            list.at = self.pool[at as usize];
            self.free.0[0].push(at);
        }
    }

    /// A list that is not meant to grow, without room to spare.
    pub fn exact(&mut self, values: &[u32]) -> List {
        if let [one] = values {
            return List { at: *one, len: 1 };
        }
        let at = self.pool.len() as u32;
        self.pool.extend(values);
        List { at, len: values.len() as u32 }
    }

    pub fn bytes(&self) -> usize {
        4 * self.pool.len() + self.free.0.iter().map(|f| 4 * f.capacity()).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_lists() {
        let mut lists = Lists::default();
        let (mut all, mut plain) = (vec![List::default(); 50], vec![Vec::new(); 50]);
        let mut r = 1u64;
        for i in 0..60_000 {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let k = (r >> 33) as usize % 50 * ((r >> 50) as usize % 50) / 50;
            if r >> 58 == 1 && lists.len() < 1 << 20 {
                let more = (r >> 40) as usize % 9;
                let from = lists.extend(&mut all[k], more);
                assert_eq!(from, plain[k].len());
                (from..from + more).for_each(|j| lists.put(&mut all[k], j, i + j as u32));
                plain[k].extend((from..from + more).map(|j| i + j as u32));
            } else if r >> 60 == 1 && !plain[k].is_empty() {
                lists.pop(&mut all[k]);
                plain[k].pop();
            } else {
                let before = lists.len();
                let room = all[k].growth();
                lists.push(&mut all[k], i);
                plain[k].push(i);
                assert!(lists.len() - before <= room);
            }
            assert_eq!(lists.get(&all[k]), plain[k]);
        }
        for (l, p) in all.iter().zip(&plain) {
            assert_eq!(lists.get(l), p);
        }
        assert!([2, 3, 4, 6, 8, 12, 16].into_iter().enumerate().all(|(c, n)| size(c) == n));
        assert!((0..60).all(|c| size(c) > u32::MAX as usize || class(size(c) as u32) == Some(c)));
    }
}
