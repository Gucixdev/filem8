//! Tables and records: csv, tsv, json (an array of objects), jsonl (one object a line) and vcf (contacts).
//! csv and tsv go straight into each other; the rest meet in a table whose first row is the header.
use crate::json::{self, J};

pub const EXTS: &[&str] = &["csv", "tsv", "json", "jsonl", "vcf"];

/// Which of these can become which: every pair of different ones.
pub fn can(from: &str, to: &str) -> bool { from != to && EXTS.contains(&from) && EXTS.contains(&to) }

pub fn convert(text: &str, from: &str, to: &str) -> Result<String, String> {
    let text = text.trim_start_matches('\u{feff}');
    match (from, to) {
        ("csv", "tsv") => return Ok(csv_to_tsv(text)),
        ("tsv", "csv") => return Ok(tsv_to_csv(text)),
        ("json", "jsonl") => {
            let J::Arr(items) = json::parse(text)? else { return Err("a JSON file becomes JSON lines only when it is an array".into()) };
            return Ok(items.iter().map(|v| json::compact(v) + "\n").collect());
        }
        ("jsonl", "json") => return Ok(json::pretty(&J::Arr(jsonl(text)?)) + "\n"),
        _ => {}
    }
    let table = match from {
        "csv" => parse_csv(text),
        "tsv" => text.lines().map(|l| l.split('\t').map(str::to_string).collect()).collect(),
        "json" => match json::parse(text)? {
            J::Arr(items) => from_objects(&items)?,
            _ => return Err("only a JSON array of objects fits a table".into()),
        },
        "jsonl" => from_objects(&jsonl(text)?)?,
        "vcf" => crate::vcard::read(text)?,
        _ => return Err(format!("cannot read .{from}")),
    };
    match to {
        "csv" => Ok(table.iter().map(|r| csv_line(r)).collect()),
        "tsv" => Ok(table.iter().map(|r| r.iter().map(|c| c.replace(['\t', '\n', '\r'], " ")).collect::<Vec<_>>().join("\t") + "\n").collect()),
        "json" => Ok(json::pretty(&J::Arr(to_objects(&table))) + "\n"),
        "jsonl" => Ok(to_objects(&table).iter().map(|v| json::compact(v) + "\n").collect()),
        "vcf" => crate::vcard::write(&table),
        _ => Err(format!("cannot write .{to}")),
    }
}

fn jsonl(text: &str) -> Result<Vec<J>, String> {
    text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| json::parse(l).map_err(|e| format!("line {}: {e}", i + 1))).collect()
}

/// Header = every key in the order first seen; a missing key is an empty cell; a nested value is its JSON text.
fn from_objects(items: &[J]) -> Result<Vec<Vec<String>>, String> {
    let mut keys: Vec<&str> = Vec::new();
    for v in items {
        let J::Obj(o) = v else { return Err("every item has to be an object to fit a table".into()) };
        for (k, _) in o { if !keys.contains(&k.as_str()) { keys.push(k); } }
    }
    if keys.is_empty() { return Err("no records found in the file".into()); }
    let mut rows = vec![keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()];
    for v in items {
        let J::Obj(o) = v else { unreachable!() };
        rows.push(keys.iter().map(|k| match o.iter().find(|(n, _)| n == k) {
            None | Some((_, J::Null)) => String::new(),
            Some((_, J::Str(s))) => s.clone(),
            Some((_, v)) => json::compact(v),
        }).collect());
    }
    Ok(rows)
}

/// A cell that is a plain number (no leading zero, no plus sign) is written as a number, `true`/`false` as booleans.
fn cell_value(c: &str) -> J {
    let digits = c.strip_prefix('-').unwrap_or(c);
    let (int, frac) = digits.split_once('.').map_or((digits, None), |(i, f)| (i, Some(f)));
    let plain = !int.is_empty() && int.bytes().all(|b| b.is_ascii_digit()) && (int == "0" || !int.starts_with('0'))
        && frac.map_or(true, |f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()));
    match c { "true" => J::Bool(true), "false" => J::Bool(false), _ if plain => J::Num(c.to_string()), _ => J::Str(c.to_string()) }
}

fn to_objects(table: &[Vec<String>]) -> Vec<J> {
    let Some(head) = table.first() else { return Vec::new() };
    table[1..].iter().filter(|r| !(r.len() == 1 && r[0].is_empty()))
        .map(|r| J::Obj(head.iter().zip(r).map(|(k, c)| (k.clone(), cell_value(c))).collect())).collect()
}

fn csv_line(r: &[String]) -> String {
    r.iter().map(|c| if c.contains([',', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() })
        .collect::<Vec<_>>().join(",") + "\n"
}
fn parse_csv(t: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut q, mut it) = (false, t.chars().peekable());
    while let Some(c) = it.next() {
        match (q, c) {
            (true, '"') if it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            (true, '"') => q = false,
            (false, '"') if cell.is_empty() => q = true,
            (false, ',') => row.push(std::mem::take(&mut cell)),
            (false, '\r') => {}
            (false, '\n') => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
            (_, c) => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row); }
    rows
}

/// Tabs and newlines inside a cell cannot live in a TSV: they become spaces.
pub fn csv_to_tsv(t: &str) -> String {
    parse_csv(t).iter().map(|r| {
        r.iter().map(|c| c.replace(['\t', '\n'], " ")).collect::<Vec<_>>().join("\t") + "\n"
    }).collect()
}

pub fn tsv_to_csv(t: &str) -> String {
    t.lines().map(|l| {
        l.split('\t').map(|c| {
            if c.contains([',', '"', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.to_string() }
        }).collect::<Vec<_>>().join(",") + "\n"
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_tables_meet_in_the_middle() {
        let json = convert("a,b,c\n1,x y,\n007,\"q,\"\"r\",true\n", "csv", "json").unwrap();
        assert_eq!(json, "[\n  {\n    \"a\": 1,\n    \"b\": \"x y\",\n    \"c\": \"\"\n  },\n  {\n    \"a\": \"007\",\n    \"b\": \"q,\\\"r\",\n    \"c\": true\n  }\n]\n");
        let back = convert(&json, "json", "csv").unwrap();
        assert_eq!(back, "a,b,c\n1,x y,\n007,\"q,\"\"r\",true\n");
        let lines = convert(&json, "json", "jsonl").unwrap();
        assert_eq!(lines, "{\"a\":1,\"b\":\"x y\",\"c\":\"\"}\n{\"a\":\"007\",\"b\":\"q,\\\"r\",\"c\":true}\n");
        assert_eq!(convert(&lines, "jsonl", "json").unwrap(), json);
    }

    #[test]
    fn objects_with_different_keys_and_nested_values_fit_a_table() {
        let t = convert("[{\"a\":1,\"n\":{\"x\":[1,2]}},{\"b\":null,\"a\":\"é\"}]", "json", "tsv").unwrap();
        assert_eq!(t, "a\tn\tb\n1\t{\"x\":[1,2]}\t\né\t\t\n");
    }

    #[test]
    fn what_does_not_fit_says_so() {
        assert!(convert("{\"a\":1}", "json", "csv").unwrap_err().contains("array of objects"));
        assert!(convert("[1,2]", "json", "csv").unwrap_err().contains("object"));
        assert!(convert("{\"a\":1}", "json", "jsonl").unwrap_err().contains("array"));
        assert!(convert("{\"a\":1}\nnope\n", "jsonl", "csv").unwrap_err().starts_with("line 2"));
        assert!(convert("[]", "json", "csv").unwrap_err().contains("no records"));
        assert!(can("csv", "json") && can("vcf", "csv") && !can("csv", "csv") && !can("csv", "xlsx"));
    }
}
