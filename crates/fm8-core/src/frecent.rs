//! Folders the user has been to, with how often and how lately, for the Ctrl+K jump. One line per folder in a plain
//! file (`path TAB visits TAB last-visit-unix-seconds`). Kept to the `CAP` best so it never grows without bound.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const CAP: usize = 400;

#[derive(Default)]
pub struct Frecent { map: HashMap<PathBuf, (u32, u64)> }

impl Frecent {
    pub fn parse(text: &str) -> Frecent {
        let mut map = HashMap::new();
        for l in text.lines() {
            let mut f = l.split('\t');
            if let (Some(p), Some(Ok(v)), Some(Ok(t)), None) = (f.next(), f.next().map(str::parse::<u32>), f.next().map(str::parse::<u64>), f.next()) {
                if !p.is_empty() { map.insert(PathBuf::from(p), (v, t)); }
            }
        }
        Frecent { map }
    }

    pub fn load(file: &Path) -> Frecent { Frecent::parse(&std::fs::read_to_string(file).unwrap_or_default()) }

    /// Written beside and renamed into place; a crash leaves the old file or none.
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(d) = file.parent() { std::fs::create_dir_all(d)?; }
        let mut rows: Vec<_> = self.map.iter().filter(|(p, _)| !p.to_string_lossy().contains(['\t', '\n'])).collect();
        rows.sort();
        let text: String = rows.iter().map(|(p, (v, t))| format!("{}\t{v}\t{t}\n", p.display())).collect();
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, file)
    }

    pub fn visit(&mut self, p: &Path, now: u64) {
        let e = self.map.entry(p.to_path_buf()).or_insert((0, now));
        e.0 = e.0.saturating_add(1);
        e.1 = now;
        if self.map.len() > CAP {
            // the folder just visited stays, however little it is worth yet
            if let Some(worst) = self.map.iter().filter(|(q, _)| q.as_path() != p).map(|(p, v)| (weight(*v, now), p)).min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(a.1))).map(|(_, p)| p.clone()) { self.map.remove(&worst); }
        }
    }

    /// How much a folder is worth jumping to: visits, discounted by how long ago the last one was. 0 for unknown.
    pub fn weight(&self, p: &Path, now: u64) -> f64 { self.map.get(p).map_or(0.0, |v| weight(*v, now)) }

    /// Folders to offer for `q`, best first: fuzzy match on the whole path (a match inside the folder's own name
    /// counts extra) plus a bonus that grows with its frecency. `extra` are folders worth offering although never
    /// visited (bookmarks, open tabs). An empty `q` lists by frecency alone. No disk access.
    pub fn ranked(&self, q: &str, extra: &[PathBuf], now: u64, limit: usize) -> Vec<PathBuf> {
        let q = q.trim().to_lowercase();
        let mut seen = std::collections::HashSet::new();
        let mut v: Vec<(f64, &PathBuf)> = Vec::new();
        for p in self.map.keys().chain(extra.iter()) {
            if !seen.insert(p) { continue; }
            let full = p.to_string_lossy().to_lowercase();
            let m = if q.is_empty() { Some(0) } else {
                let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                let whole = crate::fuzzy::score(&q, &full);
                let own = crate::fuzzy::score(&q, &name).map(|s| s + 20);
                whole.max(own)
            };
            if let Some(m) = m { v.push((m as f64 + (1.0 + self.weight(p, now)).ln() * 6.0, p)); }
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.as_os_str().len().cmp(&b.1.as_os_str().len())).then(a.1.cmp(b.1)));
        v.into_iter().take(limit).map(|(_, p)| p.clone()).collect()
    }

    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> { self.map.keys() }
    pub fn len(&self) -> usize { self.map.len() }
    pub fn is_empty(&self) -> bool { self.map.is_empty() }
}

fn weight((visits, last): (u32, u64), now: u64) -> f64 {
    let age = now.saturating_sub(last);
    let recency = match age { 0..=3599 => 4.0, 3600..=86399 => 2.0, 86400..=604799 => 1.0, _ => 0.5 };
    visits as f64 * recency
}
