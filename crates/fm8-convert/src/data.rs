//! csv <-> tsv.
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
