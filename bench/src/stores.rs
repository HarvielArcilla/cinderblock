//! The systems under test. All but differential dataflow run the same algorithm, which is
//! that of Cinderblock: none of them can answer these questions by itself, and anything
//! simpler would be slower or wrong with loops.
use crate::resp::{Reply, Resp};
use crate::state::State;
use crate::world::{Group, World};
use cinderblock::graph::Graph;
use postgres::{Client, NoTls};
use std::io::Write;

pub trait Store {
    fn name(&self) -> &'static str;
    fn load(&mut self, w: &World);
    /// Each change returns the items that became void or valid, in any order.
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32>;
    fn remove(&mut self, xs: &[u32]) -> Vec<u32>;
    fn restore(&mut self, xs: &[u32]) -> Vec<u32>;
    fn valid(&mut self, x: u32) -> bool;
    /// Many changes. Returns what changed, where an item can come up once for each time.
    fn group(&mut self, g: &Group) -> Vec<u32> {
        let mut all = self.remove(&g.take);
        all.extend(self.restore(&g.back));
        g.new.iter().for_each(|(x, inputs)| all.extend(self.add(*x, inputs)));
        all
    }
}

// ---------------------------------------------------------------- Cinderblock

#[derive(Default)]
pub struct Embedded(pub Graph);
impl Store for Embedded {
    fn name(&self) -> &'static str {
        "Cinderblock, in process"
    }
    fn load(&mut self, w: &World) {
        (0..w.items).for_each(|_| _ = self.0.add_item().unwrap());
        self.0.begin(now());
        self.0.group(&[], &[], &w.bases).unwrap();
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        self.0.begin(now());
        if x as usize == self.0.len() {
            self.0.add_item().unwrap();
        }
        if inputs.is_empty() {
            self.0.add_source(x).unwrap()
        } else {
            self.0.add_basis(x, &mut inputs.to_vec()).unwrap()
        }
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        self.0.begin(now());
        self.0.remove(xs).unwrap()
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        self.0.begin(now());
        self.0.restore(xs).unwrap()
    }
    fn valid(&mut self, x: u32) -> bool {
        self.0.is_valid(x)
    }
    fn group(&mut self, g: &Group) -> Vec<u32> {
        self.0.begin(now());
        let (mut all, more) = self.0.group(&g.take, &g.back, &g.new).unwrap();
        all.extend(more);
        all
    }
}

pub fn now() -> u64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as u64
}

pub struct Server(Resp);
impl Server {
    pub fn new(address: &str) -> Self {
        Server(Resp::connect(address))
    }
}
fn key(x: u32) -> String {
    format!("i:{x}")
}
fn command(name: &str, xs: &[u32]) -> Vec<String> {
    std::iter::once(name.to_string()).chain(xs.iter().map(|&x| key(x))).collect()
}
fn adding(x: u32, inputs: &[u32]) -> Vec<String> {
    let mut c = vec!["ADD".to_string(), key(x)];
    if !inputs.is_empty() {
        c.extend(["BASED".into(), "ON".into()]);
        c.extend(inputs.iter().map(|&i| key(i)));
    }
    c
}
fn items(r: &Reply) -> Vec<u32> {
    // As in `i:123@1`.
    r.array().iter().map(|t| t.text()[2..].split('@').next().unwrap().parse().unwrap()).collect()
}
impl Store for Server {
    fn name(&self) -> &'static str {
        "Cinderblock"
    }
    fn load(&mut self, w: &World) {
        let mut known = vec![false; w.items];
        for (x, inputs) in &w.bases {
            for &i in inputs {
                if !std::mem::replace(&mut known[i as usize], true) {
                    self.0.queue(&command("EXPECT", &[i]));
                }
            }
            known[*x as usize] = true;
            self.0.queue(&adding(*x, inputs));
        }
        for (x, _) in known.iter().enumerate().filter(|k| !k.1) {
            self.0.queue(&command("EXPECT", &[x as u32]));
        }
        self.0.flush();
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        items(&self.0.ask(&adding(x, inputs)).array()[2])
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        items(&self.0.ask(&command("REMOVE", xs)))
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        items(&self.0.ask(&command("RESTORE", xs)))
    }
    fn valid(&mut self, x: u32) -> bool {
        self.0.ask(&["VALID".to_string(), key(x)]).int() == 1
    }
}

// ---------------------------------------------------------------- PostgreSQL

pub struct Postgres(Client, postgres::Statement, Vec<postgres::Statement>);
const SQL: &str = include_str!("postgres.sql");
impl Postgres {
    pub fn new(address: &str) -> Self {
        Client::connect(address, NoTls).unwrap().batch_execute(SQL).unwrap();
        Postgres::attach(address)
    }
    /// Another client of a database that has been set up.
    pub fn attach(address: &str) -> Self {
        let mut c = Client::connect(address, NoTls).unwrap();
        let valid = c.prepare("SELECT valid FROM items WHERE id = $1").unwrap();
        let calls = ["add_basis($1, $2)", "remove($1)", "restore($1)"];
        let calls = calls.iter().map(|f| c.prepare(&format!("SELECT {f}")).unwrap()).collect();
        Postgres(c, valid, calls)
    }
    /// How many items are downstream of some, with a recursive query. Not all of them become void.
    pub fn downstream(&mut self, xs: &[u32]) -> usize {
        let q = "WITH RECURSIVE d(id) AS (SELECT unnest($1::int[]) UNION SELECT b.item FROM d \
                 JOIN inputs n ON n.item = d.id JOIN bases b ON b.id = n.basis) \
                 SELECT count(*) FROM d";
        self.0.query_one(q, &[&signed(xs)]).unwrap().get::<_, i64>(0) as usize
    }
    fn list(&mut self, call: usize, args: &[&(dyn postgres::types::ToSql + Sync)]) -> Vec<u32> {
        let r: Option<Vec<i32>> = self.0.query_one(&self.2[call], args).unwrap().get(0);
        r.unwrap_or_default().into_iter().map(|x| x as u32).collect()
    }
}
fn signed(xs: &[u32]) -> Vec<i32> {
    xs.iter().map(|&x| x as i32).collect()
}
impl Store for Postgres {
    fn name(&self) -> &'static str {
        "PostgreSQL"
    }
    fn load(&mut self, w: &World) {
        let s = State::of(w);
        let mut copy = |to: &str, rows: &mut dyn Iterator<Item = String>| {
            let mut out = self.0.copy_in(&format!("COPY {to} FROM STDIN")).unwrap();
            rows.for_each(|r| writeln!(out, "{r}").unwrap());
            out.finish().unwrap();
        };
        copy(
            "items (id, valid, place, early, source)",
            &mut (0..w.items).map(|x| {
                format!("{x}\t{}\t{}\t{}\t{}", s.place[x] > 0, s.place[x], s.early[x], s.source[x])
            }),
        );
        copy(
            "bases (id, item, missing, early)",
            &mut s.bases.iter().enumerate().map(|(i, b)| format!("{i}\t{}\t{}\t{}", b.0, b.1, b.2)),
        );
        copy("inputs (basis, item)", &mut s.inputs.iter().map(|(b, i)| format!("{b}\t{i}")));
        self.0
            .batch_execute(&format!(
                "ALTER TABLE items ADD PRIMARY KEY (id);
                 ALTER TABLE bases ADD PRIMARY KEY (id);
                 CREATE INDEX ON bases (item);
                 CREATE INDEX ON inputs (item) INCLUDE (basis);
                 CREATE INDEX ON inputs (basis) INCLUDE (item);
                 SELECT setval('clock', {}), setval('basis', {});",
                w.items + 1,
                s.bases.len() + 1
            ))
            .unwrap();
        for t in ["items", "bases", "inputs"] {
            self.0.batch_execute(&format!("VACUUM ANALYZE {t}")).unwrap();
        }
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        self.list(0, &[&(x as i32), &signed(inputs)])
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        self.list(1, &[&signed(xs)])
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        self.list(2, &[&signed(xs)])
    }
    fn valid(&mut self, x: u32) -> bool {
        self.0.query_one(&self.1, &[&(x as i32)]).unwrap().get(0)
    }
}

// ---------------------------------------------------------------- Redis

/// A script inside Redis does everything, without round trips.
pub struct Redis(Resp, String, u32);
impl Redis {
    pub fn new(address: &str) -> Self {
        let mut net = Resp::connect(address);
        let sha = net.ask(&["SCRIPT", "LOAD", include_str!("redis.lua")]).text().to_string();
        Redis(net, sha, 0)
    }
    fn call(&mut self, what: &str, args: &[u32]) -> Vec<u32> {
        let mut c = vec!["EVALSHA".to_string(), self.1.clone(), "0".into(), what.into()];
        c.extend(args.iter().map(|a| a.to_string()));
        self.0.ask(&c).array().iter().map(|r| r.int() as u32).collect()
    }
}
impl Store for Redis {
    fn name(&self) -> &'static str {
        "Redis (script)"
    }
    fn load(&mut self, w: &World) {
        let s = State::of(w);
        let net = &mut self.0;
        for x in 0..w.items {
            let k = x.to_string();
            if s.place[x] > 0 {
                net.queue(&["HSET", "place", &k, &s.place[x].to_string()]);
                net.queue(&["SETBIT", "valid", &k, "1"]);
            }
            net.queue(&["HSET", "count", &k, &s.early[x].to_string()]);
            if s.source[x] {
                net.queue(&["SETBIT", "source", &k, "1"]);
            }
        }
        for (i, b) in s.bases.iter().enumerate() {
            let k = i.to_string();
            net.queue(&["HSET", "missing", &k, &b.1.to_string()]);
            net.queue(&["HSET", "item", &k, &b.0.to_string()]);
            net.queue(&["SETBIT", "early", &k, &(b.2 as u8).to_string()]);
            net.queue(&["RPUSH", &format!("b:{}", b.0), &k]);
        }
        for (b, i) in &s.inputs {
            net.queue(&["RPUSH", &format!("u:{i}"), &b.to_string()]);
            net.queue(&["RPUSH", &format!("i:{b}"), &i.to_string()]);
        }
        net.queue(&["SET", "clock", &(w.items + 1).to_string()]);
        net.flush();
        self.2 = s.bases.len() as u32;
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        let mut args = vec![x, self.2];
        args.extend(inputs);
        self.2 += 1;
        self.call("add", &args)
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        self.call("remove", xs)
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        self.call("restore", xs)
    }
    fn valid(&mut self, x: u32) -> bool {
        self.0.ask(&["GETBIT", "valid", &x.to_string()]).int() == 1
    }
}

// ---------------------------------------------------------------- FalkorDB

/// A graph database that keeps everything in memory. One query for each step away from
/// what was removed, as a query cannot repeat updates until nothing changes.
pub struct Falkor {
    net: Resp,
    clock: u64,
    bases: u32,
}
impl Falkor {
    pub fn new(address: &str) -> Self {
        Falkor { net: Resp::connect(address), clock: 0, bases: 0 }
    }
    fn query(&mut self, params: &str, q: &str) -> Vec<Vec<i64>> {
        let q = format!("CYPHER {params} {q}");
        let r = self.net.ask(&["GRAPH.QUERY", "g", &q]);
        let parts = r.array();
        if parts.len() < 3 {
            return Vec::new();
        }
        let rows = parts[1].array().iter();
        rows.map(|row| row.array().iter().map(Reply::int).collect()).collect()
    }
    /// The same as for PostgreSQL. `None` if it takes more than ten seconds.
    pub fn downstream(&mut self, xs: &[u32]) -> Option<usize> {
        let q = format!(
            "CYPHER f={xs:?} UNWIND $f AS x MATCH (i:I {{id: x}})-[:IN|OF*0..]->(j:I) \
             RETURN count(DISTINCT j)"
        );
        self.net.queue(&["GRAPH.QUERY", "g", &q, "TIMEOUT", "10000"]);
        match self.net.one() {
            Reply::Error(_) => None,
            r => Some(r.array()[1].array()[0].array()[0].int() as usize),
        }
    }
    fn ids(&mut self, f: &[u32], q: &str) -> Vec<u32> {
        let q = format!("UNWIND $f AS x {q}");
        self.query(&format!("f={f:?}"), &q).into_iter().map(|r| r[0] as u32).collect()
    }
    fn sink(&mut self, mut f: Vec<u32>) -> Vec<u32> {
        let mut down = Vec::new();
        while !f.is_empty() {
            self.ids(&f, "MATCH (i:I {id: x}) SET i.valid = false");
            down.extend(&f);
            f = self.ids(
                &f,
                "MATCH (p:I {id: x}) WITH p MATCH (p)-[:IN]->(b) WITH b, count(*) AS c, b.early AS was \
                 SET b.missing = b.missing + c, b.early = false WITH b, was WHERE was \
                 MATCH (b)-[:OF]->(i) WITH i, count(*) AS c SET i.early = i.early - c \
                 WITH i WHERE i.valid AND i.early = 0 RETURN i.id",
            );
        }
        down
    }
    fn rise(&mut self, mut f: Vec<u32>) -> Vec<u32> {
        let mut up = Vec::new();
        while !f.is_empty() {
            self.clock += 1;
            let q = format!(
                "MATCH (i:I {{id: x}}) WHERE NOT i.valid AND NOT i.removed WITH DISTINCT i \
                 OPTIONAL MATCH (i)<-[:OF]-(b) WHERE b.missing = 0 WITH i, b \
                 OPTIONAL MATCH (b)<-[:IN]-(p) WITH i, b, max(p.place) AS last \
                 WITH i, count(b) AS holding, sum(CASE WHEN last < i.place THEN 1 ELSE 0 END) AS early \
                 WHERE i.source OR holding > 0 SET i.valid = true, i.place = \
                 CASE WHEN i.place > 0 AND (i.source OR early > 0) THEN i.place ELSE {} END, \
                 i.early = CASE WHEN i.source THEN 1 ELSE 0 END RETURN i.id",
                self.clock
            );
            f = self.ids(&f, &q);
            if f.is_empty() {
                break;
            }
            up.extend(&f);
            self.ids(
                &f,
                "MATCH (i:I {id: x}) WITH i MATCH (i)<-[:OF]-(b) WHERE b.missing = 0 \
                 WITH i, b MATCH (b)<-[:IN]-(p) \
                 WITH i, b, max(p.place) AS last WHERE last < i.place SET b.early = true \
                 WITH i, count(b) AS n SET i.early = i.early + n",
            );
            let full = self.ids(
                &f,
                "MATCH (p:I {id: x}) WITH p MATCH (p)-[:IN]->(b) WITH b, count(*) AS c SET b.missing = b.missing - c \
                 WITH b WHERE b.missing = 0 RETURN b.id",
            );
            self.ids(
                &full,
                "MATCH (b:B {id: x}) WITH b MATCH (b)-[:OF]->(i) WHERE i.valid AND NOT b.early \
                 WITH b, i MATCH (b)<-[:IN]-(p) WITH i, b, max(p.place) AS last WHERE last < i.place \
                 SET b.early = true WITH i, count(b) AS n SET i.early = i.early + n",
            );
            f = self.ids(
                &full,
                "MATCH (b:B {id: x}) WITH b MATCH (b)-[:OF]->(i) WHERE NOT i.valid AND NOT i.removed \
                 RETURN DISTINCT i.id",
            );
        }
        up
    }
}
impl Store for Falkor {
    fn name(&self) -> &'static str {
        "FalkorDB"
    }
    fn load(&mut self, w: &World) {
        let s = State::of(w);
        self.net.ask(&["GRAPH.QUERY", "g", "CREATE INDEX FOR (i:I) ON (i.id)"]);
        self.net.ask(&["GRAPH.QUERY", "g", "CREATE INDEX FOR (b:B) ON (b.id)"]);
        let all: Vec<usize> = (0..w.items).collect();
        for c in all.chunks(5000) {
            let rows: Vec<String> = c
                .iter()
                .map(|&x| {
                    format!(
                        "[{x},{},{},{},{}]",
                        s.place[x] > 0,
                        s.place[x],
                        s.early[x],
                        s.source[x]
                    )
                })
                .collect();
            let q = "UNWIND $r AS r CREATE (:I {id: r[0], valid: r[1], place: r[2], early: r[3], \
                     source: r[4], removed: false})";
            self.query(&format!("r=[{}]", rows.join(",")), q);
        }
        let all: Vec<usize> = (0..s.bases.len()).collect();
        for c in all.chunks(5000) {
            let rows: Vec<String> = c
                .iter()
                .map(|&i| format!("[{i},{},{},{}]", s.bases[i].0, s.bases[i].1, s.bases[i].2))
                .collect();
            let q = "UNWIND $r AS r MATCH (i:I {id: r[1]}) \
                     CREATE (:B {id: r[0], missing: r[2], early: r[3]})-[:OF]->(i)";
            self.query(&format!("r=[{}]", rows.join(",")), q);
        }
        for c in s.inputs.chunks(5000) {
            let rows: Vec<String> = c.iter().map(|(b, i)| format!("[{b},{i}]")).collect();
            let q = "UNWIND $r AS r MATCH (b:B {id: r[0]}), (i:I {id: r[1]}) CREATE (i)-[:IN]->(b)";
            self.query(&format!("r=[{}]", rows.join(",")), q);
        }
        (self.clock, self.bases) = (w.items as u64 + 1, s.bases.len() as u32);
    }
    fn add(&mut self, x: u32, inputs: &[u32]) -> Vec<u32> {
        self.query(
            &format!("x={x}"),
            "MERGE (i:I {id: $x}) ON CREATE SET i.valid = false, i.place = 0, i.early = 0, \
             i.source = false, i.removed = false",
        );
        if inputs.is_empty() {
            self.ids(&[x], "MATCH (i:I {id: x}) SET i.source = true, i.early = i.early + 1");
        } else {
            let b = self.bases;
            self.bases += 1;
            self.query(
                &format!("x={x} b={b} l={inputs:?}"),
                "MATCH (i:I {id: $x}) CREATE (b:B {id: $b, missing: 0, early: false})-[:OF]->(i) \
                 WITH b, i UNWIND $l AS y MATCH (p:I {id: y}) CREATE (p)-[:IN]->(b) \
                 WITH b, i, max(p.place) AS last, sum(CASE WHEN p.valid THEN 0 ELSE 1 END) AS m \
                 SET b.missing = m, b.early = (i.valid AND m = 0 AND last < i.place) \
                 WITH b, i WHERE b.early SET i.early = i.early + 1",
            );
        }
        self.rise(vec![x])
    }
    fn remove(&mut self, xs: &[u32]) -> Vec<u32> {
        let q = "MATCH (i:I {id: x}) SET i.removed = true WITH i WHERE i.valid RETURN i.id";
        let f = self.ids(xs, q);
        let mut down = self.sink(f);
        let up: std::collections::HashSet<u32> = self.rise(down.clone()).into_iter().collect();
        down.retain(|x| !up.contains(x));
        down
    }
    fn restore(&mut self, xs: &[u32]) -> Vec<u32> {
        self.ids(xs, "MATCH (i:I {id: x}) SET i.removed = false");
        self.rise(xs.to_vec())
    }
    fn valid(&mut self, x: u32) -> bool {
        let q = "MATCH (i:I {id: $x}) RETURN CASE WHEN i.valid THEN 1 ELSE 0 END";
        self.query(&format!("x={x}"), q)[0][0] == 1
    }
}
