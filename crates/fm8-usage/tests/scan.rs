use fm8_usage::{scan, Opts, Progress};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;

fn tree(tag: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("usage-{tag}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("a/deep")).unwrap();
    std::fs::create_dir_all(d.join("b")).unwrap();
    std::fs::write(d.join("a/big.bin"), vec![1u8; 300_000]).unwrap();
    std::fs::write(d.join("a/deep/x.txt"), vec![2u8; 20_000]).unwrap();
    std::fs::write(d.join("b/y.txt"), vec![3u8; 5_000]).unwrap();
    std::fs::write(d.join("top.txt"), "t").unwrap();
    d
}

fn find<'a>(n: &'a fm8_usage::Node, name: &str) -> &'a fm8_usage::Node { n.children.iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no {name} in {:?}", n.children.iter().map(|c| &c.name).collect::<Vec<_>>())) }

#[test]
fn a_folder_is_the_sum_of_its_parts_and_matches_du() {
    let d = tree("sum");
    let p = Progress::default();
    let n = scan(&d, &p, &Opts::default());
    assert_eq!(p.files.load(Relaxed), 4);
    assert_eq!(n.files, 4);
    let kids: u64 = n.children.iter().map(|c| c.size).sum();
    assert_eq!(n.size, std::fs::metadata(&d).unwrap().blocks() * 512 + kids);
    assert!(find(find(&n, "a"), "big.bin").size >= 300_000, "a file holds at least its length");
    let names: Vec<_> = n.children.iter().map(|c| c.size).collect();
    assert!(names.windows(2).all(|w| w[0] >= w[1]), "largest first: {names:?}");
    if let Ok(o) = Command::new("du").args(["-s", "-B1"]).arg(&d).output() {
        let du: u64 = String::from_utf8_lossy(&o.stdout).split_whitespace().next().unwrap().parse().unwrap();
        assert_eq!(n.size, du, "same number as du -s -B1");
    } else { eprintln!("SKIPPED: du"); }
}

#[test]
fn symlinks_are_not_followed_and_hard_links_count_once() {
    let d = tree("links");
    std::os::unix::fs::symlink(&d, d.join("loop")).unwrap();
    std::os::unix::fs::symlink("/", d.join("rootlink")).unwrap();
    let base = scan(&tree("links0"), &Progress::default(), &Opts::default()).size;
    std::fs::hard_link(d.join("a/big.bin"), d.join("b/big-again.bin")).unwrap();
    let n = scan(&d, &Progress::default(), &Opts::default());
    let big = find(find(&n, "a"), "big.bin").size;
    let again = find(find(&n, "b"), "big-again.bin").size;
    assert!(big == 0 || again == 0, "one of the two names carries the size: {big} {again}");
    assert!(n.size < base + 20_000, "links added {} bytes", n.size as i64 - base as i64);
    assert!(!find(&n, "loop").dir);
}

#[test]
fn a_busy_folder_folds_its_small_tail_and_keeps_the_total() {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("usage-many");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for i in 0..50 { std::fs::write(d.join(format!("f{i:02}")), vec![0u8; 1000 * (i + 1)]).unwrap(); }
    let full = scan(&d, &Progress::default(), &Opts { keep: 1000, one_fs: true });
    let cut = scan(&d, &Progress::default(), &Opts { keep: 10, one_fs: true });
    assert_eq!(cut.children.len(), 11);
    let tail = cut.children.last().unwrap();
    assert!(tail.other && tail.name == "40 more" && tail.files == 40, "{tail:?}");
    assert_eq!(cut.size, full.size, "folding loses no bytes");
    assert_eq!(cut.files, 50);
    assert!(cut.children[..10].iter().all(|c| c.size >= 40_000), "the ten kept are the ten largest");
}

#[test]
fn cancel_stops_the_scan_and_returns_what_there_is() {
    let d = tree("cancel");
    let p = Progress::default();
    p.cancel.store(true, Relaxed);
    let n = scan(&d, &p, &Opts::default());
    assert!(n.children.is_empty() && n.dir);
}

#[test]
fn an_unreadable_folder_is_counted_not_fatal_and_a_missing_one_is_empty() {
    use std::os::unix::fs::PermissionsExt;
    let d = tree("denied");
    let locked = d.join("b");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let p = Progress::default();
    let n = scan(&d, &p, &Opts::default());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if unsafe { libc_geteuid() } != 0 { assert_eq!(p.errors.load(Relaxed), 1); assert!(find(&n, "b").children.is_empty()); }
    let p = Progress::default();
    let m = scan(&d.join("nope"), &p, &Opts::default());
    assert_eq!((m.size, p.errors.load(Relaxed)), (0, 1));
}

extern "C" { #[link_name = "geteuid"] fn libc_geteuid() -> u32; }
