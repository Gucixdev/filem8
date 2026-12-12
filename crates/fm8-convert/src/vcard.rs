//! vCard (.vcf) as a table with the columns name, phone, email, org. Several phones or e-mails of one contact
//! share a cell, joined with "; ". Quoted-printable values (vCard 2.1 from old phones) are kept as written.
pub const HEADER: [&str; 4] = ["name", "phone", "email", "org"];

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '\\' { out.push(c); continue; }
        match it.next() { Some('n' | 'N') => out.push('\n'), Some(c) => out.push(c), None => out.push('\\') }
    }
    out
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\r', "").replace('\n', "\\n")
}

/// Header row first. A card without a name takes its e-mail or phone as the name.
pub fn read(text: &str) -> Result<Vec<Vec<String>>, String> {
    // a line that starts with a space or tab continues the one before
    let mut lines: Vec<String> = Vec::new();
    for l in text.replace("\r\n", "\n").replace('\r', "\n").lines() {
        match (l.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(l.to_string()),
        }
    }
    let mut rows = vec![HEADER.iter().map(|s| s.to_string()).collect::<Vec<_>>()];
    let mut card: Option<[Vec<String>; 4]> = None;
    for l in &lines {
        let Some((key, value)) = l.split_once(':') else { continue };
        let name = key.split(';').next().unwrap_or("").to_ascii_uppercase();
        let name = name.rsplit('.').next().unwrap_or("").to_string(); // `item1.TEL` from some exporters
        match (name.as_str(), card.as_mut()) {
            ("BEGIN", _) if value.eq_ignore_ascii_case("VCARD") => card = Some(Default::default()),
            ("END", Some(_)) if value.eq_ignore_ascii_case("VCARD") => {
                let c = card.take().unwrap();
                let mut row: Vec<String> = c.iter().map(|v| v.join("; ")).collect();
                if row[0].is_empty() { row[0] = [row[2].clone(), row[1].clone()].into_iter().find(|s| !s.is_empty()).unwrap_or_default(); }
                rows.push(row);
            }
            ("FN", Some(c)) => c[0].push(unescape(value)),
            ("N", Some(c)) if c[0].is_empty() => {
                // family;given;additional;prefix;suffix
                let f: Vec<&str> = value.split(';').collect();
                let given = f.get(1).copied().unwrap_or("");
                c[0].push(unescape(format!("{given} {}", f[0]).trim()));
            }
            ("TEL", Some(c)) => c[1].push(unescape(value)),
            ("EMAIL", Some(c)) => c[2].push(unescape(value)),
            ("ORG", Some(c)) => c[3].push(unescape(&value.replace(';', ", ").trim_end_matches([',', ' ']).to_string())),
            _ => {}
        }
    }
    if rows.len() == 1 { return Err("no contacts found in the file".into()); }
    Ok(rows)
}

pub fn write(table: &[Vec<String>]) -> Result<String, String> {
    let head: Vec<String> = table.first().map(|h| h.iter().map(|c| c.trim().to_lowercase()).collect()).unwrap_or_default();
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.as_str()));
    let (name, phone, email, org) = (
        col(&["name", "fn", "full name"]), col(&["phone", "tel", "mobile", "telephone"]),
        col(&["email", "e-mail", "mail"]), col(&["org", "company", "organization"]),
    );
    if name.is_none() { return Err("a contact list needs a column called name".into()); }
    let mut out = String::new();
    for row in &table[1..] {
        let cell = |c: Option<usize>| c.and_then(|i| row.get(i)).map(|s| s.trim()).unwrap_or("");
        let n = cell(name);
        if n.is_empty() && cell(phone).is_empty() && cell(email).is_empty() { continue; }
        out.push_str("BEGIN:VCARD\r\nVERSION:3.0\r\n");
        out.push_str(&format!("FN:{}\r\n", escape(n)));
        let (given, family) = n.rsplit_once(' ').unwrap_or((n, ""));
        let (given, family) = if family.is_empty() { ("", given) } else { (given, family) };
        out.push_str(&format!("N:{};{};;;\r\n", escape(family), escape(given)));
        for t in cell(phone).split("; ").filter(|s| !s.is_empty()) { out.push_str(&format!("TEL:{}\r\n", escape(t))); }
        for m in cell(email).split("; ").filter(|s| !s.is_empty()) { out.push_str(&format!("EMAIL:{}\r\n", escape(m))); }
        if !cell(org).is_empty() { out.push_str(&format!("ORG:{}\r\n", escape(cell(org)))); }
        out.push_str("END:VCARD\r\n");
    }
    if out.is_empty() { return Err("no contacts in the table".into()); }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_reads_with_folded_lines_params_and_escapes() {
        let t = "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Kowalski;Jan;;;\r\nTEL;TYPE=CELL:+48 111\r\nTEL;TYPE=HOME:+48 222\r\nitem1.EMAIL:jan\r\n @example.com\r\nORG:Acme\\, Inc;Sales\r\nNOTE:ignored\r\nEND:VCARD\r\nBEGIN:VCARD\r\nEMAIL:only@mail.x\r\nEND:VCARD\r\n";
        let r = read(t).unwrap();
        assert_eq!(r[0], HEADER);
        assert_eq!(r[1], ["Jan Kowalski", "+48 111; +48 222", "jan@example.com", "Acme, Inc, Sales"]);
        assert_eq!(r[2][0], "only@mail.x", "no name: the e-mail stands in");
        assert!(read("nothing here").is_err());
    }

    #[test]
    fn a_table_writes_cards_and_reads_back_the_same() {
        let table: Vec<Vec<String>> = vec![
            vec!["Name".into(), "Phone".into(), "Company".into()],
            vec!["Ada, Lovelace".into(), "1; 2".into(), "A;B".into()],
            vec!["".into(), "".into(), "".into()],
        ];
        let v = write(&table).unwrap();
        assert!(v.contains("FN:Ada\\, Lovelace\r\n") && v.matches("BEGIN:VCARD").count() == 1, "{v}");
        assert_eq!(v.matches("TEL:").count(), 2, "two numbers are two TEL lines: {v}");
        let r = read(&v).unwrap();
        assert_eq!(r[1][0], "Ada, Lovelace");
        assert_eq!(r[1][1], "1; 2");
        assert!(write(&[vec!["phone".into()], vec!["1".into()]]).unwrap_err().contains("name"));
    }
}
