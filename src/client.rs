//! The command line for a server.

use std::io::{self, BufRead, BufReader, IsTerminal, Write};
use std::net::TcpStream;

enum Reply {
    Line(String),
    Number(String),
    Nothing,
    List(Vec<Reply>),
    Error(String),
}

fn read(input: &mut impl BufRead) -> io::Result<Reply> {
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Err(io::Error::other("the server closed the connection"));
    }
    let strange = || io::Error::other("the server does not speak the protocol");
    let line = line.trim_end();
    let (kind, rest) = line.split_at_checked(1).ok_or_else(strange)?;
    let number = || rest.parse::<i64>().map_err(|_| strange());
    Ok(match kind {
        "+" => Reply::Line(rest.into()),
        "-" => Reply::Error(rest.strip_prefix("ERR ").unwrap_or(rest).into()),
        ":" => Reply::Number(rest.into()),
        "$" => {
            let Ok(n) = usize::try_from(number()?) else { return Ok(Reply::Nothing) };
            let mut bytes = vec![0; n + 2];
            input.read_exact(&mut bytes)?;
            Reply::Line(String::from_utf8_lossy(&bytes[..n]).into_owned())
        }
        "*" => Reply::List((0..number()?).map(|_| read(input)).collect::<io::Result<_>>()?),
        _ => return Err(strange()),
    })
}

fn changed(void: &[Reply], valid: &[Reply], out: &mut impl Write) -> io::Result<()> {
    for (what, list) in [("void", void), ("valid", valid)] {
        for r in list {
            if let Reply::Line(t) = r {
                writeln!(out, "  now {what}: {t}")?;
            }
        }
    }
    Ok(())
}

fn show(reply: &Reply, out: &mut impl Write) -> io::Result<()> {
    match reply {
        Reply::Line(t) | Reply::Number(t) => writeln!(out, "{}", t.trim_end()),
        Reply::Nothing => writeln!(out, "(no such item)"),
        Reply::Error(t) => writeln!(out, "error: {t}"),
        Reply::List(l) => match &l[..] {
            [] => writeln!(out, "(nothing)"),
            // The reply to ADD.
            [Reply::Line(item), Reply::List(void), Reply::List(valid)] => {
                writeln!(out, "{item}")?;
                changed(void, valid, out)
            }
            // The reply to COMMIT.
            [Reply::List(items), Reply::List(void), Reply::List(valid)] => {
                items.iter().try_for_each(|r| show(r, out))?;
                changed(void, valid, out)
            }
            all => all.iter().try_for_each(|r| show(r, out)),
        },
    }
}

/// Splits a line into words. Words with spaces are in quotes, where `\"` and `\\` stand for
/// a quote and a backslash.
fn split(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut chars = line.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let Some(first) = chars.next() else { return Some(words) };
        let mut word = String::new();
        if first == '"' {
            loop {
                match chars.next()? {
                    '"' => break,
                    '\\' => word.push(chars.next()?),
                    c => word.push(c),
                }
            }
        } else {
            word.push(first);
            while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                word.push(c);
            }
        }
        words.push(word);
    }
}

/// Sends one command, or everything from the standard input if there is none. Returns whether
/// all went well.
pub fn run(address: &str, command: &[String]) -> io::Result<bool> {
    let mut stream = TcpStream::connect(address)?;
    stream.set_nodelay(true)?;
    let mut replies = BufReader::new(stream.try_clone()?);
    let mut good = true;
    let mut send = |words: &[String]| {
        let mut bytes = format!("*{}\r\n", words.len()).into_bytes();
        for w in words {
            bytes.extend(format!("${}\r\n{w}\r\n", w.len()).bytes());
        }
        stream.write_all(&bytes)?;
        let reply = read(&mut replies)?;
        good &= !matches!(reply, Reply::Error(_));
        show(&reply, &mut io::stdout().lock())
    };
    if !command.is_empty() {
        send(command)?;
        return Ok(good);
    }
    let prompt = io::stdin().is_terminal();
    let mut line = String::new();
    loop {
        if prompt {
            print!("> ");
            io::stdout().flush()?;
        }
        line.clear();
        if io::stdin().lock().read_line(&mut line)? == 0 {
            return Ok(good);
        }
        match split(&line) {
            Some(words) if words.is_empty() => {}
            Some(words) if matches!(&words[0].to_lowercase()[..], "exit" | "quit") => {
                return Ok(good)
            }
            Some(words) => send(&words)?,
            None => println!("error: a quote is not closed"),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn words() {
        let split = |s| super::split(s).map(|w| w.join("|"));
        assert_eq!(
            split("ADD a  VALUE \"x \\\"y\\\" \\\\ é\" ").unwrap(),
            "ADD|a|VALUE|x \"y\" \\ é"
        );
        assert_eq!(split("ADD a VALUE \"\"").unwrap(), "ADD|a|VALUE|");
        assert_eq!((split(" ").unwrap().as_str(), split("a \"b")), ("", None));
    }
}
