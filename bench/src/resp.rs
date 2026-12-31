//! A small client for servers that speak the Redis protocol.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

#[derive(Debug)]
pub enum Reply {
    Int(i64),
    Text(String),
    Array(Vec<Reply>),
    Null,
    Error(String),
}
impl Reply {
    pub fn int(&self) -> i64 {
        match self {
            Reply::Int(n) => *n,
            Reply::Text(t) => t.parse().unwrap(),
            r => panic!("{r:?}"),
        }
    }
    pub fn text(&self) -> &str {
        if let Reply::Text(t) = self {
            t
        } else {
            panic!("{self:?}")
        }
    }
    pub fn array(&self) -> &[Reply] {
        if let Reply::Array(a) = self {
            a
        } else {
            panic!("{self:?}")
        }
    }
}

pub struct Resp {
    out: Vec<u8>,
    waiting: usize,
    input: BufReader<TcpStream>,
}
impl Resp {
    pub fn connect(address: &str) -> Self {
        let s = TcpStream::connect(address).unwrap();
        s.set_nodelay(true).unwrap();
        Resp { out: Vec::new(), waiting: 0, input: BufReader::with_capacity(1 << 16, s) }
    }
    pub fn queue<S: AsRef<[u8]>>(&mut self, words: &[S]) {
        write!(self.out, "*{}\r\n", words.len()).unwrap();
        for w in words {
            write!(self.out, "${}\r\n", w.as_ref().len()).unwrap();
            self.out.extend(w.as_ref());
            self.out.extend(b"\r\n");
        }
        self.waiting += 1;
        if self.waiting == 500 {
            self.flush();
        }
    }
    fn send(&mut self) {
        self.input.get_mut().write_all(&self.out).unwrap();
        self.out.clear();
    }
    pub fn flush(&mut self) {
        self.send();
        for _ in 0..std::mem::take(&mut self.waiting) {
            if let Reply::Error(e) = self.reply() {
                panic!("{e}");
            }
        }
    }
    /// The reply to the one command that is queued, which can be an error.
    pub fn one(&mut self) -> Reply {
        self.waiting = 0;
        self.send();
        self.reply()
    }
    pub fn ask<S: AsRef<[u8]>>(&mut self, words: &[S]) -> Reply {
        self.queue(words);
        self.waiting = 0;
        self.send();
        match self.reply() {
            Reply::Error(e) => panic!("{e}"),
            r => r,
        }
    }
    /// Like [`ask`](Self::ask), but keeps nothing of the reply. Millions of small texts would slow
    /// down whatever else this process does.
    pub fn skip<S: AsRef<[u8]>>(&mut self, words: &[S]) {
        self.queue(words);
        self.waiting = 0;
        self.send();
        let (mut left, mut line) = (1u64, Vec::new());
        while left > 0 {
            line.clear();
            self.input.read_until(b'\n', &mut line).unwrap();
            let number =
                || std::str::from_utf8(&line[1..]).unwrap().trim_end().parse::<u64>().unwrap();
            left -= 1;
            match line[0] {
                b'*' => left += number(),
                b'$' if line[1] != b'-' => {
                    std::io::copy(&mut (&mut self.input).take(number() + 2), &mut std::io::sink())
                        .unwrap();
                }
                b'-' => panic!("{}", String::from_utf8_lossy(&line)),
                _ => {}
            }
        }
    }
    fn reply(&mut self) -> Reply {
        let mut line = String::new();
        self.input.read_line(&mut line).unwrap();
        let (kind, rest) = line.trim_end().split_at(1);
        match kind {
            "+" => Reply::Text(rest.into()),
            "-" => Reply::Error(rest.into()),
            ":" => Reply::Int(rest.parse().unwrap()),
            "$" if rest == "-1" => Reply::Null,
            "$" => {
                let mut b = vec![0; rest.parse::<usize>().unwrap() + 2];
                self.input.read_exact(&mut b).unwrap();
                b.truncate(b.len() - 2);
                Reply::Text(String::from_utf8(b).unwrap())
            }
            "*" => Reply::Array((0..rest.parse::<i64>().unwrap()).map(|_| self.reply()).collect()),
            _ => panic!("strange reply {line}"),
        }
    }
}
