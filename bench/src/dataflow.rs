//! Differential dataflow, which keeps the result of a query up to date. Here, the query is
//! the definition: what follows from the sources.
use crate::stores::Store;
use crate::world::{Group, World};
use differential_dataflow::input::{Input, InputSession};
use differential_dataflow::operators::iterate::Iterate;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use timely::dataflow::operators::probe::Handle;
use timely::worker::Worker;

type Session<D> = InputSession<u64, D, isize>;
/// What all workers found.
pub type Changes = Arc<Mutex<Vec<(u32, isize)>>>;

pub struct Dataflow<'a> {
    worker: &'a mut Worker,
    sources: Session<u32>,
    /// Basis and item.
    bases: Session<(u32, u32)>,
    /// Input, and the basis with its number of inputs.
    inputs: Session<(u32, (u32, u32))>,
    probe: Handle<u64>,
    changes: Changes,
    now: u64,
    /// What to take away if an item is removed.
    of: HashMap<u32, (bool, Vec<u32>, bool)>,
    next: u32,
    valid: std::collections::HashSet<u32>,
}

impl<'a> Dataflow<'a> {
    pub fn new(worker: &'a mut Worker) -> Self {
        Dataflow::with(worker, Changes::default())
    }

    /// Works for the first worker until that is done.
    pub fn help(worker: &'a mut Worker, changes: Changes) {
        let Dataflow { worker, sources, bases, inputs, probe, .. } =
            Dataflow::with(worker, changes);
        drop((sources, bases, inputs));
        while !probe.done() {
            worker.step_or_park(None);
        }
    }

    pub fn with(worker: &'a mut Worker, changes: Changes) -> Self {
        let probe = Handle::new();
        let seen = changes.clone();
        let (sources, bases, inputs) = worker.dataflow::<u64, _, _>(|scope| {
            let (a, sources) = scope.new_collection::<u32, isize>();
            let (b, bases) = scope.new_collection::<(u32, u32), isize>();
            let (c, inputs) = scope.new_collection::<(u32, (u32, u32)), isize>();
            let start = sources.clone();
            start
                .iterate(|scope, valid| {
                    let met = valid
                        .map(|x| (x, ()))
                        .join_map(inputs.enter(scope), |_, _, basis| *basis)
                        .threshold(|basis, n| (*n == basis.1 as isize) as isize);
                    met.map(|(b, _)| (b, ()))
                        .join_map(bases.enter(scope), |_, _, item| *item)
                        .concat(sources.enter(scope))
                        .distinct()
                })
                .consolidate()
                .inspect(move |(x, _, d)| seen.lock().unwrap().push((*x, *d)))
                .probe_with(&probe);
            (a, b, c)
        });
        let (of, valid) = Default::default();
        Dataflow { worker, sources, bases, inputs, probe, changes, now: 0, of, next: 0, valid }
    }

    fn put(&mut self, x: u32, inputs: &[u32]) {
        let entry = self.of.entry(x).or_default();
        if inputs.is_empty() {
            if !entry.0 && !entry.2 {
                self.sources.insert(x);
            }
            entry.0 = true;
            return;
        }
        let b = self.next;
        self.next += 1;
        entry.1.push(b);
        if !entry.2 {
            self.bases.insert((b, x));
        }
        inputs.iter().for_each(|&i| self.inputs.insert((i, (b, inputs.len() as u32))));
    }

    fn run(&mut self) -> Vec<u32> {
        self.now += 1;
        self.sources.advance_to(self.now);
        self.bases.advance_to(self.now);
        self.inputs.advance_to(self.now);
        self.sources.flush();
        self.bases.flush();
        self.inputs.flush();
        while self.probe.less_than(&self.now) {
            self.worker.step();
        }
        let mut sum: HashMap<u32, isize> = HashMap::new();
        self.changes.lock().unwrap().drain(..).for_each(|(x, d)| *sum.entry(x).or_default() += d);
        sum.retain(|_, d| *d != 0);
        for (&x, &d) in &sum {
            if d > 0 {
                self.valid.insert(x);
            } else {
                self.valid.remove(&x);
            }
        }
        sum.into_keys().collect()
    }

    fn switch(&mut self, xs: &[u32], removed: bool) {
        for &x in xs {
            let entry = self.of.entry(x).or_default();
            if entry.2 == removed {
                continue;
            }
            entry.2 = removed;
            let d = if removed { -1 } else { 1 };
            if entry.0 {
                self.sources.update(x, d);
            }
            entry.1.iter().for_each(|&b| self.bases.update((b, x), d));
        }
    }
}

impl Store for Dataflow<'_> {
    fn name(&self) -> &'static str {
        "Differential dataflow, in process"
    }
    fn load(&mut self, w: &World) {
        w.bases.iter().for_each(|(x, inputs)| self.put(*x, inputs));
        self.run();
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        self.put(x, inputs);
        self.run()
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        self.switch(xs, true);
        self.run()
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        self.switch(xs, false);
        self.run()
    }
    fn group(&mut self, g: &Group) -> Vec<u32> {
        self.switch(&g.take, true);
        self.switch(&g.back, false);
        g.new.iter().for_each(|(x, inputs)| self.put(*x, inputs));
        self.run()
    }
    fn valid(&mut self, x: u32) -> bool {
        self.valid.contains(&x)
    }
}
