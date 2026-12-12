//! The ways the folder can be shown: list, details (more columns), tree (folders open in place) and Miller
//! (the parent folder beside the list, the folder under the cursor in the preview pane).
//! Every view is the same `entries` list drawn differently, so marks, copy, trash and the wheel work in all of them.
use fm8_core::listing::{compare, human_size, list_blocking, Entry, Sort};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View { List, Details, Tree, Miller }

impl View {
    pub const ALL: [View; 4] = [View::List, View::Details, View::Tree, View::Miller];

    pub fn name(self) -> &'static str {
        match self { View::List => "list", View::Details => "details", View::Tree => "tree", View::Miller => "miller" }
    }

    pub fn label(self) -> &'static str {
        match self { View::List => "List", View::Details => "Details", View::Tree => "Tree", View::Miller => "Miller" }
    }

    pub fn parse(s: &str) -> View {
        View::ALL.into_iter().find(|v| v.name() == s).unwrap_or(View::List)
    }
}

/// How deep a tree opens; a loop of links cannot run it away.
const MAX_DEPTH: usize = 8;

/// `entries` with every open folder followed by its children (same order rules), and each row's depth.
/// Links to folders are shown but never opened.
pub fn flatten(entries: Vec<Entry>, open: &HashSet<PathBuf>, show_hidden: bool, sort: Sort) -> (Vec<Entry>, Vec<usize>) {
    let (mut out, mut depth) = (Vec::new(), Vec::new());
    fn walk(level: Vec<Entry>, d: usize, open: &HashSet<PathBuf>, hidden: bool, sort: Sort, out: &mut Vec<Entry>, depth: &mut Vec<usize>) {
        for e in level {
            let kids = if e.is_dir && !e.is_symlink && d < MAX_DEPTH && open.contains(&e.path) { list_blocking(&e.path).ok() } else { None };
            out.push(e);
            depth.push(d);
            if let Some(mut k) = kids {
                if !hidden { k.retain(|x| !x.hidden); }
                k.sort_by(|a, b| compare(a, b, sort));
                walk(k, d + 1, open, hidden, sort, out, depth);
            }
        }
    }
    walk(entries, 0, open, show_hidden, sort, &mut out, &mut depth);
    (out, depth)
}

fn mark(e: &Entry) -> &'static str { if e.is_dir { "/" } else { " " } }

fn size(e: &Entry) -> String { if e.is_dir { format!("{} items", e.items) } else { human_size(e.size) } }

/// Name, size, date, permissions.
pub fn details_row(e: &Entry) -> String {
    format!("{}{}\t{}\t{}\t{}", mark(e), e.name, size(e), e.modified.map(date).unwrap_or_default(), perms(e.mode))
}

/// The name indented by its depth, a folder with a fold mark, then the size.
pub fn tree_row(e: &Entry, depth: usize, open: bool) -> String {
    let fold = if !e.is_dir { ' ' } else if open { 'v' } else { '>' };
    format!("{}{fold} {}\t{}", "  ".repeat(depth), e.name, size(e))
}

pub fn perms(mode: u32) -> String {
    (0..9).map(|i| if mode & (0o400 >> i) != 0 { b"rwx"[i % 3] as char } else { '-' }).collect()
}

/// `2023-11-14 22:13` in UTC (no time zone database is read).
pub fn date(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // days since 1970-01-01 to a civil date (proleptic Gregorian)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(secs: u64) -> SystemTime { UNIX_EPOCH + Duration::from_secs(secs) }

    #[test]
    fn dates_come_out_right_across_leap_years_and_the_epoch() {
        assert_eq!(date(at(0)), "1970-01-01 00:00");
        assert_eq!(date(at(1_700_000_000)), "2023-11-14 22:13");
        assert_eq!(date(at(951_782_400)), "2000-02-29 00:00");
        assert_eq!(date(at(1_709_251_199)), "2024-02-29 23:59");
        assert_eq!(date(at(1_709_251_200)), "2024-03-01 00:00");
    }

    #[test]
    fn permissions_read_like_ls() {
        assert_eq!(perms(0o755), "rwxr-xr-x");
        assert_eq!(perms(0o640), "rw-r-----");
        assert_eq!(perms(0), "---------");
    }

    #[test]
    fn view_names_round_trip_and_an_unknown_one_is_the_list() {
        for v in View::ALL { assert_eq!(View::parse(v.name()), v); }
        assert_eq!(View::parse("compact"), View::List);
        assert_eq!(View::parse(""), View::List);
    }
}
