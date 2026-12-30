//! The state that the algorithm starts from, to load other systems with.
use crate::world::World;

pub struct State {
    /// Zero if the item is not valid.
    pub place: Vec<u64>,
    /// Early bases of each item, with one more for a source.
    pub early: Vec<u32>,
    pub source: Vec<bool>,
    /// For each basis with inputs: item, inputs that are not valid, and whether it is early.
    pub bases: Vec<(u32, u32, bool)>,
    pub inputs: Vec<(u32, u32)>,
}

impl State {
    pub fn of(w: &World) -> State {
        let mut s = State {
            place: vec![0; w.items],
            early: vec![0; w.items],
            source: vec![false; w.items],
            bases: Vec::new(),
            inputs: Vec::new(),
        };
        let mut uses: Vec<Vec<u32>> = vec![Vec::new(); w.items];
        let mut queue = std::collections::VecDeque::new();
        for (x, inputs) in &w.bases {
            if inputs.is_empty() {
                s.source[*x as usize] = true;
                queue.push_back(*x);
                continue;
            }
            for i in inputs {
                uses[*i as usize].push(s.bases.len() as u32);
                s.inputs.push((s.bases.len() as u32, *i));
            }
            s.bases.push((*x, inputs.len() as u32, false));
        }
        let mut clock = 1;
        while let Some(x) = queue.pop_front() {
            if s.place[x as usize] != 0 {
                continue;
            }
            s.place[x as usize] = clock;
            clock += 1;
            for &b in &uses[x as usize] {
                let b = &mut s.bases[b as usize];
                b.1 -= 1;
                if b.1 == 0 {
                    queue.push_back(b.0);
                }
            }
        }
        let mut last = vec![0; s.bases.len()];
        for &(b, i) in &s.inputs {
            last[b as usize] = last[b as usize].max(s.place[i as usize]);
        }
        for (b, last) in s.bases.iter_mut().zip(last) {
            b.2 = b.1 == 0 && last < s.place[b.0 as usize];
            s.early[b.0 as usize] += b.2 as u32;
        }
        for x in 0..w.items {
            s.early[x] += s.source[x] as u32;
        }
        s
    }
}
