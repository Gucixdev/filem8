//! A small JSON reader and writer for the data routes (json, jsonl, tables). Numbers keep their written text, so
//! `1.50` and `12345678901234567890` come out as they went in. Nesting deeper than 64 levels is refused.
#[derive(Clone, Debug, PartialEq)]
pub enum J { Null, Bool(bool), Num(String), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }

const MAX_DEPTH: usize = 64;

pub fn parse(t: &str) -> Result<J, String> {
    let mut p = P { s: t.as_bytes(), i: 0 };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.s.len() { return Err(p.err("text after the value")); }
    Ok(v)
}

struct P<'a> { s: &'a [u8], i: usize }

impl P<'_> {
    fn err(&self, what: &str) -> String {
        let line = self.s[..self.i.min(self.s.len())].iter().filter(|&&b| b == b'\n').count() + 1;
        format!("not valid JSON: {what} (line {line})")
    }
    fn ws(&mut self) { while matches!(self.s.get(self.i), Some(b' ' | b'\t' | b'\n' | b'\r')) { self.i += 1; } }
    fn eat(&mut self, c: u8) -> bool { if self.s.get(self.i) == Some(&c) { self.i += 1; true } else { false } }
    fn word(&mut self, w: &str, v: J) -> Result<J, String> {
        if self.s[self.i..].starts_with(w.as_bytes()) { self.i += w.len(); Ok(v) } else { Err(self.err("unknown word")) }
    }

    fn value(&mut self, depth: usize) -> Result<J, String> {
        if depth > MAX_DEPTH { return Err(self.err("nested too deep")); }
        self.ws();
        match self.s.get(self.i) {
            None => Err(self.err("it ends early")),
            Some(b'{') => {
                self.i += 1;
                let mut o = Vec::new();
                self.ws();
                if self.eat(b'}') { return Ok(J::Obj(o)); }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') { return Err(self.err("a key in quotes was expected")); }
                    let k = self.string()?;
                    self.ws();
                    if !self.eat(b':') { return Err(self.err("`:` was expected")); }
                    o.push((k, self.value(depth + 1)?));
                    self.ws();
                    if self.eat(b',') { continue; }
                    if self.eat(b'}') { return Ok(J::Obj(o)); }
                    return Err(self.err("`,` or `}` was expected"));
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut a = Vec::new();
                self.ws();
                if self.eat(b']') { return Ok(J::Arr(a)); }
                loop {
                    a.push(self.value(depth + 1)?);
                    self.ws();
                    if self.eat(b',') { continue; }
                    if self.eat(b']') { return Ok(J::Arr(a)); }
                    return Err(self.err("`,` or `]` was expected"));
                }
            }
            Some(b'"') => Ok(J::Str(self.string()?)),
            Some(b't') => self.word("true", J::Bool(true)),
            Some(b'f') => self.word("false", J::Bool(false)),
            Some(b'n') => self.word("null", J::Null),
            Some(b'-' | b'0'..=b'9') => {
                let from = self.i;
                while matches!(self.s.get(self.i), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) { self.i += 1; }
                let n = std::str::from_utf8(&self.s[from..self.i]).unwrap_or("");
                if n.parse::<f64>().is_err() { return Err(self.err("a number was expected")); }
                Ok(J::Num(n.to_string()))
            }
            Some(_) => Err(self.err("a value was expected")),
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let h = self.s.get(self.i..self.i + 4).and_then(|b| std::str::from_utf8(b).ok()).and_then(|h| u32::from_str_radix(h, 16).ok());
        self.i += 4;
        h.ok_or_else(|| self.err("a \\u escape needs 4 hex digits"))
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // the opening quote
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(&c) = self.s.get(self.i) else { return Err(self.err("a string is not closed")) };
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).map_err(|_| self.err("a string is not UTF-8")),
                b'\\' => {
                    let Some(&e) = self.s.get(self.i) else { return Err(self.err("a string is not closed")) };
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"', b'\\' => '\\', b'/' => '/', b'b' => '\u{8}', b'f' => '\u{c}',
                        b'n' => '\n', b'r' => '\r', b't' => '\t',
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) && self.s[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let lo = self.hex4()?;
                                u = 0x10000 + ((u - 0xD800) << 10) + lo.wrapping_sub(0xDC00);
                            }
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        _ => return Err(self.err("an unknown escape")),
                    };
                    let mut b = [0; 4];
                    out.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                }
                c if c < 0x20 => return Err(self.err("a raw line break or control character inside a string")),
                c => out.push(c),
            }
        }
    }
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""), '\\' => out.push_str("\\\\"), '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"), '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// One line.
pub fn compact(v: &J) -> String {
    let mut s = String::new();
    write(v, None, 0, &mut s);
    s
}

/// Two-space indent, one member per line.
pub fn pretty(v: &J) -> String {
    let mut s = String::new();
    write(v, Some(2), 0, &mut s);
    s
}

fn write(v: &J, indent: Option<usize>, level: usize, out: &mut String) {
    let nl = |out: &mut String, level: usize| if let Some(n) = indent { out.push('\n'); out.push_str(&" ".repeat(n * level)); };
    match v {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Num(n) => out.push_str(n),
        J::Str(s) => quote(s, out),
        J::Arr(a) if a.is_empty() => out.push_str("[]"),
        J::Obj(o) if o.is_empty() => out.push_str("{}"),
        J::Arr(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 { out.push(','); }
                nl(out, level + 1);
                write(x, indent, level + 1, out);
            }
            nl(out, level);
            out.push(']');
        }
        J::Obj(o) => {
            out.push('{');
            for (i, (k, x)) in o.iter().enumerate() {
                if i > 0 { out.push(','); }
                nl(out, level + 1);
                quote(k, out);
                out.push_str(if indent.is_some() { ": " } else { ":" });
                write(x, indent, level + 1, out);
            }
            nl(out, level);
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip_and_numbers_keep_their_text() {
        let src = r#"{"a":[1,1.50,-2e3,12345678901234567890,true,null],"b":{"c":"x\ny\"z\u00e9\ud83d\ude00"},"e":[],"f":{}}"#;
        let v = parse(src).unwrap();
        let back = compact(&v);
        assert_eq!(back, r#"{"a":[1,1.50,-2e3,12345678901234567890,true,null],"b":{"c":"x\ny\"zé😀"},"e":[],"f":{}}"#);
        assert_eq!(parse(&back).unwrap(), v);
        assert_eq!(pretty(&parse("[{\"a\":1}]").unwrap()), "[\n  {\n    \"a\": 1\n  }\n]");
    }

    #[test]
    fn bad_input_names_the_problem_and_the_line() {
        for (t, want) in [("{\"a\":1,}", "key"), ("[1 2]", "`,` or `]`"), ("\"abc", "not closed"), ("[1]x", "after the value"), ("", "early"), ("{\"a\":1\n,\"b\"}", "line 2")] {
            let e = parse(t).unwrap_err();
            assert!(e.contains(want), "{t:?} -> {e}");
        }
        let deep = "[".repeat(100) + &"]".repeat(100);
        assert!(parse(&deep).unwrap_err().contains("too deep"));
    }
}
