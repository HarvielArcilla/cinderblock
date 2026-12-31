//! The graph against the proved program and against brute force.
use cinderblock::graph::Graph;

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn numbers(line: &str) -> Vec<u32> {
    line.split(' ').skip(1).filter(|w| !w.is_empty()).map(|w| w.parse().unwrap()).collect()
}

/// `lean.trace` is the output of `proofs/Trace.lean`.
#[test]
fn agrees_with_the_proved_program() {
    let (mut g, mut n, mut checked) = (Graph::default(), 0, 0);
    for line in include_str!("lean.trace").lines() {
        let mut v = numbers(line);
        g.begin(0);
        match line.split(' ').next().unwrap() {
            "new" => {
                (g, n) = (Graph::default(), v[0]);
                (0..n).for_each(|_| _ = g.add_item().unwrap());
            }
            "add" if v.len() == 1 => drop(g.add_source(v[0]).unwrap()),
            "add" => drop(g.add_basis(v.remove(0), &mut v).unwrap()),
            "remove" => drop(g.remove(&v).unwrap()),
            "restore" => drop(g.restore(&v).unwrap()),
            "valid" => {
                assert_eq!((0..n).filter(|&x| g.is_valid(x)).collect::<Vec<_>>(), v);
                g.check();
                checked += 1;
            }
            _ => panic!("{line}"),
        }
    }
    assert_eq!(checked, 12_000);
}

/// The definition itself: what follows from the sources.
fn truth(sources: &[bool], removed: &[bool], bases: &[(u32, Vec<u32>)]) -> Vec<bool> {
    let mut valid: Vec<bool> = sources.iter().zip(removed).map(|(s, r)| *s && !r).collect();
    loop {
        let mut more = false;
        for (x, inputs) in bases {
            let x = *x as usize;
            if !valid[x] && !removed[x] && inputs.iter().all(|&i| valid[i as usize]) {
                (valid[x], more) = (true, true);
            }
        }
        if !more {
            return valid;
        }
    }
}

/// Larger graphs. `loops` of 0 means that items are only based on earlier ones.
fn random(seed: u64, n: usize, updates: usize, loops: usize) {
    let mut r = Random(seed * 77 + 1);
    let mut g = Graph::default();
    let (mut sources, mut removed) = (vec![false; n], vec![false; n]);
    let mut bases: Vec<(u32, Vec<u32>)> = Vec::new();
    (0..n).for_each(|_| _ = g.add_item().unwrap());
    let mut before = vec![false; n];
    for step in 0..updates {
        let x = r.below(n);
        let mut told: Vec<u32>;
        g.begin(0);
        match r.below(10) {
            _ if step < n && loops == 0 => {
                // Each item gets all its bases at once.
                told = Vec::new();
                for _ in 0..1 + r.below(3) {
                    let mut inputs: Vec<u32> =
                        (0..r.below(4).min(step)).map(|_| r.below(step) as u32).collect();
                    if inputs.is_empty() {
                        sources[step] = true;
                        told.extend(g.add_source(step as u32).unwrap());
                    } else {
                        bases.push((step as u32, inputs.clone()));
                        told.extend(g.add_basis(step as u32, &mut inputs).unwrap());
                    }
                }
            }
            0..5 if loops > 0 => {
                let k = r.below(4);
                let mut inputs: Vec<u32> = (0..k).map(|_| r.below(n) as u32).collect();
                if k == 0 {
                    sources[x] = true;
                    told = g.add_source(x as u32).unwrap();
                } else {
                    bases.push((x as u32, inputs.clone()));
                    told = g.add_basis(x as u32, &mut inputs).unwrap();
                }
            }
            0..7 => {
                let xs: Vec<u32> = (0..1 + r.below(4)).map(|_| r.below(n) as u32).collect();
                xs.iter().for_each(|&x| removed[x as usize] = true);
                told = g.remove(&xs).unwrap();
            }
            _ => {
                let xs: Vec<u32> = (0..1 + r.below(9)).map(|_| r.below(n) as u32).collect();
                xs.iter().for_each(|&x| removed[x as usize] = false);
                told = g.restore(&xs).unwrap();
            }
        }
        let now = truth(&sources, &removed, &bases);
        let changed: Vec<u32> =
            (0..n as u32).filter(|&x| now[x as usize] != before[x as usize]).collect();
        told.sort_unstable();
        assert_eq!(told, changed, "seed {seed}, step {step}");
        for x in 0..n as u32 {
            assert_eq!(g.is_valid(x), now[x as usize]);
        }
        g.check();
        before = now;
    }
    // Every explanation ends.
    for x in 0..n as u32 {
        let (mut x, mut steps) = (x, 0);
        while let Some(basis) = g.why(x, u64::MAX) {
            assert!(basis.iter().all(|&p| g.is_valid(p)) && steps < n);
            (x, steps) = (basis[0], steps + 1);
        }
        assert!(!g.is_valid(x) || g.is_source(x));
    }
}

#[test]
fn agrees_with_the_definition() {
    for seed in 0..60 {
        random(seed, 5 + seed as usize, 300, 1);
        random(seed, 5 + 2 * seed as usize, 400, 0);
    }
}

/// Groups of changes do the same as the definition says, however they are linked, and also when places
/// get new numbers. Lean: `group_is_exact`, `only_order_matters`.
#[test]
fn groups_agree_with_the_definition() {
    for seed in 1..400u64 {
        let mut r = Random(seed * 131);
        let n = 4 + seed as usize % 60;
        let mut g = Graph::default();
        g.much = [1, 5, 1000][seed as usize % 3];
        g.small = if seed % 5 == 0 { 50 } else { u64::MAX };
        let (mut sources, mut removed) = (vec![false; n], vec![false; n]);
        let mut bases: Vec<(u32, Vec<u32>)> = Vec::new();
        (0..n).for_each(|_| _ = g.add_item().unwrap());
        let mut before = vec![false; n];
        for step in 0..60 {
            if r.below(9) == 0 {
                g.skip_places();
            }
            g.begin(step);
            let some = |r: &mut Random, most: usize| -> Vec<u32> {
                (0..r.below(most)).map(|_| r.below(n) as u32).collect()
            };
            let (take, back) = (some(&mut r, 5), some(&mut r, 7));
            let most = if step == 0 { 3 * n } else { 6 };
            let new: Vec<(u32, Vec<u32>)> =
                (0..r.below(most)).map(|_| (r.below(n) as u32, some(&mut r, 5))).collect();
            take.iter().for_each(|&x| removed[x as usize] = true);
            back.iter().for_each(|&x| removed[x as usize] = false);
            for (x, inputs) in &new {
                match inputs.is_empty() {
                    true => sources[*x as usize] = true,
                    false => bases.push((*x, inputs.clone())),
                }
            }
            let (mut void, mut valid) = g.group(&take, &back, &new).unwrap();
            let now = truth(&sources, &removed, &bases);
            let changed = |to: bool| -> Vec<u32> {
                (0..n as u32)
                    .filter(|&x| now[x as usize] == to && before[x as usize] != to)
                    .collect()
            };
            void.sort_unstable();
            valid.sort_unstable();
            assert_eq!((void, valid), (changed(false), changed(true)), "seed {seed}, {step}");
            g.check();
            before = now;
        }
    }
}

/// Lean: `no_wasted_work`, `sink_cost`.
#[test]
fn removal_only_follows_what_is_lost() {
    let mut g = Graph::default();
    g.small = u64::MAX;
    let n = 100_000;
    (0..n).for_each(|_| _ = g.add_item().unwrap());
    g.add_source(0).unwrap();
    g.add_source(1).unwrap();
    for x in 2..n {
        // Everything rests on 0 or 1. Only every hundredth rests on 0 alone.
        g.add_basis(x, &mut vec![0]).unwrap();
        if x % 100 != 0 {
            g.add_basis(x, &mut vec![1]).unwrap();
        }
    }
    g.steps = 0;
    assert_eq!(g.remove(&[0]).unwrap().len() as u32, 1 + n / 100 - 1);
    assert!(g.steps <= (n + n / 50) as u64);
    g.restore(&[0]).unwrap();
    // Items with the same inputs share them.
    let mut g = Graph::default();
    (0..1010).for_each(|_| _ = g.add_item().unwrap());
    (0..10).for_each(|x| drop(g.add_source(x).unwrap()));
    (10..1010).for_each(|x| drop(g.add_basis(x, &mut (0..10).collect()).unwrap()));
    g.steps = 0;
    assert_eq!(
        (g.sets(), g.remove(&(0..10).collect::<Vec<_>>()).unwrap().len(), g.steps),
        (1, 1010, 10 + 1000)
    );
}

/// Whatever does not fit is refused as a whole.
/// Lean: `no_wasted_work`, `order_lasts`. If items are only based on older ones from the start,
/// nothing is voided that then comes back.
#[test]
fn without_late_bases_nothing_is_voided_in_vain() {
    for seed in 1..=50 {
        let (mut r, mut g, n) = (Random(seed), Graph::default(), 400);
        g.begin(0);
        for x in 0..n {
            assert_eq!(g.add_item().unwrap(), x);
            if x < 20 {
                g.add_source(x).unwrap();
            } else {
                for _ in 0..1 + r.below(3) {
                    let mut inputs: Vec<u32> =
                        (0..1 + r.below(3)).map(|_| r.below(x as usize) as u32).collect();
                    g.add_basis(x, &mut inputs).unwrap();
                }
            }
        }
        let mut lost = 0;
        for _ in 0..200 {
            let x = [r.below(n as usize) as u32];
            lost += g.remove(&x).unwrap().len();
            if r.below(2) == 0 {
                g.restore(&x).unwrap();
            }
        }
        assert!(lost > 100);
        assert_eq!(g.brief, 0, "seed {seed}");
        g.check();
    }
}

#[test]
fn a_full_graph_says_so() {
    let mut g = Graph::default();
    g.limit(3000);
    let mut refused = 0;
    let mut r = Random(5);
    for step in 0..3000 {
        g.begin(step);
        let before: Vec<bool> = (0..g.len() as u32).map(|x| g.is_valid(x)).collect();
        let n = g.len();
        let result = match r.below(10) {
            0..2 if n < 60 => g.add_item().and_then(|x| g.add_source(x)),
            0..5 if n > 9 => {
                let mut inputs = (0..1 + r.below(4)).map(|_| r.below(n) as u32).collect();
                g.add_basis(r.below(n) as u32, &mut inputs)
            }
            5..8 if n > 9 => g.remove(&[r.below(n) as u32]),
            _ if n > 9 => g.restore(&[r.below(n) as u32]),
            _ => continue,
        };
        if result.is_err() {
            refused += 1;
            assert!((0..before.len()).all(|x| before[x] == g.is_valid(x as u32)));
        }
        g.check();
    }
    assert!(refused > 500, "{refused}");
}

#[test]
fn dry_runs_leave_no_trace() {
    let mut r = Random(9);
    let mut g = Graph::default();
    (0..40).for_each(|_| _ = g.add_item().unwrap());
    for step in 0..3000 {
        g.begin(step);
        let x = r.below(40) as u32;
        match r.below(6) {
            0 => drop(g.add_source(x).unwrap()),
            1 | 2 => {
                let mut inputs = (0..1 + r.below(3)).map(|_| r.below(40) as u32).collect();
                drop(g.add_basis(x, &mut inputs).unwrap())
            }
            3 => drop(g.remove(&[x]).unwrap()),
            _ => drop(g.restore(&[x]).unwrap()),
        }
        let state =
            |g: &Graph| (0..40).map(|x| (g.is_valid(x), g.is_removed(x))).collect::<Vec<_>>();
        let before = state(&g);
        g.begin(step);
        let xs = [r.below(40) as u32, r.below(40) as u32];
        let mut dry = g.dry_remove(&xs);
        assert_eq!(state(&g), before);
        g.check();
        if r.below(4) == 0 {
            let mut real = g.remove(&xs).unwrap();
            dry.sort();
            real.sort();
            assert_eq!(dry, real);
        }
    }
}
