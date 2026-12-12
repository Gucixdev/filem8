use fm8_core::frecent::Frecent;
use std::path::{Path, PathBuf};

const H: u64 = 3600;
const D: u64 = 24 * H;

#[test]
fn a_folder_visited_more_and_more_lately_weighs_more() {
    let mut f = Frecent::default();
    let now = 100 * D;
    for _ in 0..3 { f.visit(Path::new("/often"), now - 40 * D); }
    f.visit(Path::new("/once-now"), now);
    for _ in 0..3 { f.visit(Path::new("/often-now"), now); }
    assert_eq!(f.weight(Path::new("/never"), now), 0.0);
    assert!(f.weight(Path::new("/often-now"), now) > f.weight(Path::new("/once-now"), now), "more visits");
    assert!(f.weight(Path::new("/once-now"), now) > f.weight(Path::new("/often"), now) / 3.0 * 2.0, "a visit just now beats the same visit long ago");
    assert_eq!(f.weight(Path::new("/once-now"), now), 4.0);
    assert_eq!(f.weight(Path::new("/once-now"), now + 2 * H), 2.0);
    assert_eq!(f.weight(Path::new("/once-now"), now + 2 * D), 1.0);
    assert_eq!(f.weight(Path::new("/once-now"), now + 30 * D), 0.5);
}

#[test]
fn it_survives_a_save_and_a_load_and_ignores_damaged_lines() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frecent-rt");
    let _ = std::fs::remove_dir_all(&dir);
    let file = dir.join("visited.tsv");
    let mut f = Frecent::default();
    f.visit(Path::new("/a b/ü"), 10);
    f.visit(Path::new("/a b/ü"), 20);
    f.visit(Path::new("/tab\there"), 5);
    f.save(&file).unwrap();
    assert!(!dir.join("visited.tmp").exists());
    let g = Frecent::load(&file);
    assert_eq!(g.len(), 1, "a path with a tab in it is not written");
    assert_eq!(g.weight(Path::new("/a b/ü"), 20), 8.0);
    let h = Frecent::parse("/ok\t2\t7\nno tabs\n/x\tnot-a-number\t1\n\t1\t1\n/y\t1\t2\textra\n");
    assert_eq!(h.paths().collect::<Vec<_>>(), [&PathBuf::from("/ok")]);
    assert!(Frecent::load(&dir.join("missing")).is_empty());
}

#[test]
fn it_keeps_the_four_hundred_best_and_never_drops_the_folder_just_visited() {
    let mut f = Frecent::default();
    let now = 1000 * D;
    for i in 0..399 { for _ in 0..5 { f.visit(Path::new(&format!("/keep/{i}")), now); } }
    // worth 8, more than the newcomer will be (4), less than the others (20)
    f.visit(Path::new("/weak"), now);
    f.visit(Path::new("/weak"), now);
    assert_eq!(f.len(), 400);
    f.visit(Path::new("/new"), now);
    assert_eq!(f.len(), 400);
    assert_eq!(f.weight(Path::new("/weak"), now), 0.0, "the least worth of the others went");
    assert_eq!(f.weight(Path::new("/new"), now), 4.0, "the newcomer stays although it is worth less than the rest");
    assert!(f.weight(Path::new("/keep/0"), now) > 0.0 && f.weight(Path::new("/keep/398"), now) > 0.0);
}

fn pb(s: &str) -> PathBuf { PathBuf::from(s) }

#[test]
fn ranked_matches_loosely_and_prefers_what_you_visit() {
    let mut f = Frecent::default();
    let now = 500 * D;
    for _ in 0..6 { f.visit(Path::new("/home/u/projects/film-tools"), now); }
    f.visit(Path::new("/home/u/music/film-scores"), now);
    f.visit(Path::new("/home/u/zz"), now);
    let r = f.ranked("film", &[], now, 10);
    assert_eq!(r, [pb("/home/u/projects/film-tools"), pb("/home/u/music/film-scores")], "docs does not match, the visited one comes first");
    assert_eq!(f.ranked("fm8", &[], now, 10), Vec::<PathBuf>::new(), "no f-m-8 in order anywhere");
    assert_eq!(f.ranked("pfm", &[], now, 10), [pb("/home/u/projects/film-tools")], "letters across the path");
    assert_eq!(f.ranked("", &[], now, 2), [pb("/home/u/projects/film-tools"), pb("/home/u/zz")], "no query: by frecency, then shorter path, limit applies");
}

#[test]
fn ranked_offers_extra_folders_once_and_a_match_in_the_name_beats_one_in_the_path() {
    let mut f = Frecent::default();
    let now = 500 * D;
    f.visit(Path::new("/srv/data/x"), now);
    let extra = [pb("/srv/data/x"), pb("/srv/data/data"), pb("/srv/data/y")];
    let r = f.ranked("data", &extra, now, 10);
    assert_eq!(r.iter().filter(|p| **p == pb("/srv/data/x")).count(), 1, "a bookmark that was also visited is listed once");
    assert_eq!(r[0], pb("/srv/data/data"), "the folder named data wins over folders merely under data");
    assert_eq!(f.ranked("ZZ", &extra, now, 10).len(), 0);
    assert_eq!(f.ranked("  Y ", &extra, now, 10)[0], pb("/srv/data/y"), "case and outer spaces do not matter");
}
