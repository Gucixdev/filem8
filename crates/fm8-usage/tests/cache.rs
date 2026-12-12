use fm8_usage::cache::{self, decode, descend, encode};
use fm8_usage::Node;
use std::path::{Path, PathBuf};

fn n(name: &str, size: u64, dir: bool, children: Vec<Node>) -> Node { Node { name: name.into(), size, files: children.iter().map(|c| c.files).sum::<u64>() + (!dir) as u64, dir, other: false, children } }

/// /data/x: a (big.bin, deep (t.txt)), b, "5 more" (folded)
fn sample() -> Node {
    let mut other = n("5 more", 10, false, vec![]);
    other.other = true;
    other.files = 5;
    n("/data/x", 1000, true, vec![
        n("a", 700, true, vec![n("big.bin", 500, false, vec![]), n("deep", 100, true, vec![n("t.txt", 90, false, vec![])])]),
        n("b", 200, true, vec![]),
        other,
    ])
}

fn dir(tag: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("usage-cache-{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn a_tree_comes_back_as_it_went_in() {
    let t = sample();
    let (at, back) = decode(&encode(Path::new("/data/x"), 1234, &t), Path::new("/data/x")).unwrap();
    assert_eq!((at, back), (1234, t));
}

#[test]
fn names_that_are_not_ascii_survive() {
    let t = n("/d/ü", 1, true, vec![n("zażółć gęślą 🙂.txt", 1, false, vec![])]);
    assert_eq!(decode(&encode(Path::new("/d/ü"), 1, &t), Path::new("/d/ü")).unwrap().1, t);
}

#[test]
fn a_file_for_another_folder_a_cut_file_and_a_damaged_one_are_misses() {
    let bytes = encode(Path::new("/data/x"), 1, &sample());
    assert!(decode(&bytes, Path::new("/data/y")).is_none(), "another folder's file");
    for cut in [0, 3, 12, bytes.len() / 2, bytes.len() - 1] {
        assert!(decode(&bytes[..cut], Path::new("/data/x")).is_none(), "cut at {cut}");
    }
    let mut more = bytes.clone();
    more.push(0);
    assert!(decode(&more, Path::new("/data/x")).is_none(), "trailing bytes");
    let mut bad = bytes.clone();
    bad[0] = b'X';
    assert!(decode(&bad, Path::new("/data/x")).is_none(), "wrong magic");
    // a child count that promises far more than the file holds must fail, not reserve memory for it
    let mut huge = encode(Path::new("/r"), 1, &n("r", 0, true, vec![]));
    let l = huge.len();
    huge[l - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode(&huge, Path::new("/r")).is_none());
}

#[test]
fn a_tree_nested_beyond_reason_is_refused() {
    let mut t = n("leaf", 0, true, vec![]);
    for _ in 0..600 { t = n("d", 0, true, vec![t]); }
    assert!(decode(&encode(Path::new("/r"), 1, &t), Path::new("/r")).is_none());
}

#[test]
fn descend_follows_names_and_stops_at_files_folded_nodes_and_gaps() {
    let t = sample();
    assert_eq!(descend(&t, Path::new("")), Some(vec![]));
    assert_eq!(descend(&t, Path::new("a/deep")), Some(vec![0, 1]));
    assert_eq!(descend(&t, Path::new("b")), Some(vec![1]));
    assert_eq!(descend(&t, Path::new("a/big.bin")), None, "a file is not a folder");
    assert_eq!(descend(&t, Path::new("5 more")), None, "the folded tail cannot be entered");
    assert_eq!(descend(&t, Path::new("nope")), None);
    assert_eq!(descend(&t, Path::new("../a")), None);
}

#[test]
fn stored_scans_are_found_for_the_folder_and_for_folders_below_it() {
    let d = dir("find");
    cache::store(&d, Path::new("/data/x"), 77, &sample()).unwrap();
    let f = cache::find(&d, Path::new("/data/x")).unwrap();
    assert_eq!((f.root.as_path(), f.at, f.trail.as_slice()), (Path::new("/data/x"), 77, &[][..]));
    let f = cache::find(&d, Path::new("/data/x/a/deep")).unwrap();
    assert_eq!((f.root.as_path(), f.trail.as_slice()), (Path::new("/data/x"), &[0, 1][..]));
    assert!(cache::find(&d, Path::new("/data/x/missing")).is_none(), "below the scan but not in it");
    assert!(cache::find(&d, Path::new("/data/y")).is_none(), "beside it");
    assert!(cache::find(&d, Path::new("/data")).is_none(), "above it: the scan does not cover the parent");
}

#[test]
fn the_nearest_scan_wins_and_a_rescan_replaces_the_file() {
    let d = dir("near");
    cache::store(&d, Path::new("/data/x"), 1, &sample()).unwrap();
    let inner = sample().children.remove(0);
    cache::store(&d, Path::new("/data/x/a"), 2, &inner).unwrap();
    assert_eq!(cache::find(&d, Path::new("/data/x/a/deep")).unwrap().root, Path::new("/data/x/a"));
    cache::store(&d, Path::new("/data/x/a"), 3, &inner).unwrap();
    assert_eq!(cache::find(&d, Path::new("/data/x/a")).unwrap().at, 3);
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2, "one file per folder, no temp files left");
}

#[test]
fn a_damaged_file_on_disk_is_a_miss_not_a_crash() {
    let d = dir("damaged");
    cache::store(&d, Path::new("/data/x"), 1, &sample()).unwrap();
    let f = std::fs::read_dir(&d).unwrap().next().unwrap().unwrap().path();
    let b = std::fs::read(&f).unwrap();
    std::fs::write(&f, &b[..b.len() / 2]).unwrap();
    assert!(cache::find(&d, Path::new("/data/x")).is_none());
    assert!(cache::find(&dir("nothing-here"), Path::new("/data/x")).is_none());
}

#[test]
fn ages_read_in_the_largest_whole_unit() {
    for (secs, want) in [(0, "just now"), (59, "just now"), (60, "1 min ago"), (3599, "59 min ago"), (3600, "1 h ago"), (86399, "23 h ago"), (86400, "1 d ago"), (86400 * 40, "40 d ago")] {
        assert_eq!(cache::age(secs), want, "{secs} s");
    }
}
