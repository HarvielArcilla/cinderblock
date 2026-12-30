//! The Redis protocol (RESP2): commands in, replies out.

use std::ops::Range;

/// The most words of a command.
pub(crate) const MAX_ARGS: usize = 1 << 16;
/// The most bytes of a word.
const MAX_ARG: usize = 1 << 20;
/// The reply if there is no such item.
pub(crate) const NOTHING: &[u8] = b"$-1\r\n";
/// The reply if all went well and there is nothing to say.
pub(crate) const OK: &[u8] = b"+OK\r\n";

/// Finds one command at the start of `input`: an array of strings, or a plain
/// line of words as typed into telnet. Returns how long it is, or `None` if it
/// is not all there yet.
pub(crate) fn parse(
    input: &[u8],
    args: &mut Vec<Range<usize>>,
) -> Result<Option<usize>, &'static str> {
    /// The line at `at`, without its end, and where the next starts.
    fn line(input: &[u8], at: usize) -> Result<Option<(Range<usize>, usize)>, &'static str> {
        let rest = &input[at.min(input.len())..];
        match rest.iter().take(MAX_ARG).position(|&b| b == b'\n') {
            Some(n) => {
                let end = if n > 0 && rest[n - 1] == b'\r' { n - 1 } else { n };
                Ok(Some((at..at + end, at + n + 1)))
            }
            None if rest.len() >= MAX_ARG => Err("line too long"),
            None => Ok(None),
        }
    }
    fn number(digits: &[u8], max: usize) -> Option<usize> {
        if digits.is_empty() || digits.len() > 8 || !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(digits.iter().fold(0, |n, d| 10 * n + (d - b'0') as usize)).filter(|&n| n <= max)
    }

    args.clear();
    let Some((head, mut at)) = line(input, 0)? else { return Ok(None) };
    if input.first() != Some(&b'*') {
        let mut from = head.start;
        for word in input[head.clone()].split(|b| b.is_ascii_whitespace()) {
            if !word.is_empty() {
                args.push(from..from + word.len());
            }
            from += word.len() + 1;
        }
        return if args.len() > MAX_ARGS { Err("too many arguments") } else { Ok(Some(at)) };
    }
    let n = number(&input[head.start + 1..head.end], MAX_ARGS).ok_or("bad array length")?;
    for _ in 0..n {
        let Some((head, next)) = line(input, at)? else { return Ok(None) };
        let digits = input[head].strip_prefix(b"$").ok_or("expected a string")?;
        let len = number(digits, MAX_ARG).ok_or("bad string length")?;
        if input.len() < next + len + 2 {
            return Ok(None);
        }
        args.push(next..next + len);
        at = next + len + 2;
    }
    Ok(Some(at))
}

pub(crate) fn int(out: &mut Vec<u8>, n: impl TryInto<i128>) {
    let n = n.try_into().unwrap_or(0);
    out.push(b':');
    digits(out, n);
    out.extend(b"\r\n");
}

pub(crate) fn digits(out: &mut Vec<u8>, n: i128) {
    if n < 0 {
        out.push(b'-');
    }
    let mut n = n.unsigned_abs() as u64;
    let mut buffer = [0; 20];
    let mut at = buffer.len();
    loop {
        at -= 1;
        buffer[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    out.extend(&buffer[at..]);
}

pub(crate) fn text(out: &mut Vec<u8>, s: &str) {
    out.push(b'$');
    digits(out, s.len() as i128);
    out.extend(b"\r\n");
    out.extend(s.as_bytes());
    out.extend(b"\r\n");
}

pub(crate) fn array(out: &mut Vec<u8>, n: usize) {
    out.push(b'*');
    digits(out, n as i128);
    out.extend(b"\r\n");
}

pub(crate) fn error(out: &mut Vec<u8>, why: impl std::fmt::Display) {
    let why = why.to_string();
    out.extend(b"-ERR ");
    out.extend(why.bytes().map(|b| if matches!(b, b'\r' | b'\n') { b' ' } else { b }));
    out.extend(b"\r\n");
}
