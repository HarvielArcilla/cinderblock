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
        if self.len.is_power_of_two() {
            2 * self.len as usize
        } else {
            0
        }
    }
}

/// Lists only grow. Each has room for the next power of two, and moves when that is
/// used up. The old place is given to another list.
#[derive(Default)]
pub(crate) struct Lists {
    pool: Vec<u32>,
    /// Places that are free, by the logarithm of their size.
    free: [Vec<u32>; 32],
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
        self.free[class].pop().unwrap_or_else(|| {
            let at = self.pool.len();
            self.pool.resize(at + (1 << class), 0);
            at as u32
        })
    }

    pub fn push(&mut self, list: &mut List, value: u32) {
        match list.len {
            0 => list.at = value,
            1 => {
                let at = self.room(1);
                self.pool[at as usize] = list.at;
                self.pool[at as usize + 1] = value;
                list.at = at;
            }
            n => {
                if n.is_power_of_two() {
                    let class = n.trailing_zeros() as usize;
                    let at = self.room(class + 1);
                    let old = list.at as usize;
                    self.pool.copy_within(old..old + n as usize, at as usize);
                    self.free[class].push(list.at);
                    list.at = at;
                }
                self.pool[(list.at + n) as usize] = value;
            }
        }
        list.len += 1;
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
        4 * self.pool.capacity() + self.free.iter().map(|f| 4 * f.capacity()).sum::<usize>()
    }
}
