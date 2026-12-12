#![cfg(feature = "filesystem")]
//! The Filesystem module end to end: the wheel offers Usage for a folder and for empty space, picking it scans on a
//! worker thread and shows the panel; clicking a folder goes in, Backspace comes back, "Open here" takes the tab there.
use filem8::app::App;
use filem8::modules::filesystem::{Filesystem, Mode};
use fm8_ui::*;
use std::f32::consts::TAU;
use std::path::PathBuf;

const W: u32 = 1200;
const H: u32 = 800;
const C: Vec2 = Vec2 { x: 600.0, y: 400.0 };

fn at(r: f32, a: f32) -> Vec2 { v2(C.x + r * a.sin(), C.y - r * a.cos()) }
fn frame(app: &mut App, ui: &mut Ui, ev: &[Event]) -> soft::Framebuffer { render_frame(ui, W, H, 1.0, 0.0, ev, |ui| app.build(ui)) }

fn settle(app: &mut App) {
    for _ in 0..800 {
        app.tick();
        if !app.tabs[app.active].model.loading && !app.transfers_active() { break; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.tick();
}

/// disk/{big/{one 400k, two 200k}, mid 100k, small 10k, empty/}
fn env(tag: &str) -> (App, Ui, PathBuf) {
    let d = std::env::temp_dir().join(format!("fm8-fs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let disk = d.join("disk");
    std::fs::create_dir_all(disk.join("big")).unwrap();
    std::fs::create_dir_all(disk.join("empty")).unwrap();
    std::fs::write(disk.join("big/one"), vec![1u8; 400_000]).unwrap();
    std::fs::write(disk.join("big/two"), vec![1u8; 200_000]).unwrap();
    std::fs::write(disk.join("mid"), vec![1u8; 100_000]).unwrap();
    std::fs::write(disk.join("small"), vec![1u8; 10_000]).unwrap();
    let mut app = App::new_in(d.clone(), None, None, false);
    // scans are kept under the test's own folder, never in the real cache
    fs(&mut app).set_cache_dir_for_test(Some(d.join("cache")));
    let mut ui = Ui::new(Theme::dark());
    settle(&mut app);
    frame(&mut app, &mut ui, &[]);
    (app, ui, disk)
}

fn group(app: &mut App, p: &PathBuf, label: &str, kid: &str) -> (f32, f32) {
    let items = app.wheel_labels_for_test(p.clone());
    let n = items.len();
    let i = items.iter().position(|(l, _)| l == label).unwrap_or_else(|| panic!("no {label} in {items:?}"));
    let kids = &items[i].1;
    let j = kids.iter().position(|k| k == kid).unwrap();
    let parent = TAU / n as f32 * i as f32;
    (parent, parent + (j as f32 - (kids.len() as f32 - 1.0) / 2.0) * (TAU / kids.len().max(8) as f32))
}

fn usage(app: &mut App, ui: &mut Ui, p: &PathBuf, kid: &str) {
    let (parent, sub) = group(app, p, "Usage", kid);
    app.open_wheel_for_test(p.clone(), C);
    frame(app, ui, &[Event::MouseMove(C)]);
    for r in [0.5, 0.9, 1.3] { frame(app, ui, &[Event::MouseMove(at(PIE_HUB + PIE_RING * r, parent))]); }
    frame(app, ui, &[Event::MouseMove(at(PIE_HUB + PIE_RING * 1.5, sub))]);
    frame(app, ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
}

fn fs(app: &mut App) -> &mut Filesystem { app.modules.iter_mut().find_map(|m| m.as_any_mut().downcast_mut::<Filesystem>()).unwrap() }

fn wait_scan(app: &mut App, ui: &mut Ui) {
    for _ in 0..600 {
        frame(app, ui, &[]);
        app.tick();
        if fs(app).state_for_test() == (false, true) { break; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(fs(app).state_for_test(), (false, true), "the scan finished and its panel is up");
    frame(app, ui, &[]);
}

#[test]
fn usage_is_offered_for_a_folder_and_for_empty_space_but_not_for_a_file() {
    let (mut app, _ui, disk) = env("offer");
    let g = app.wheel_labels_for_test(disk.join("big"));
    let u = g.iter().find(|(l, _)| l == "Usage").expect("Usage on a folder");
    assert_eq!(u.1, ["Treemap", "Bubbles"]);
    assert!(app.wheel_labels_for_test(disk.join("mid")).iter().all(|(l, _)| l != "Usage"), "not for a file");
    assert!(app.wheel_labels_empty_for_test().iter().any(|(l, k)| l == "Usage" && k == &["Treemap", "Bubbles"]), "and for the folder you are in");
    let i = app.modules.iter().position(|m| m.id() == "filesystem").unwrap();
    app.set_module(i, false);
    assert!(app.wheel_labels_for_test(disk.join("big")).iter().all(|(l, _)| l != "Usage"), "not when switched off");
}

#[test]
fn picking_usage_scans_off_the_window_thread_and_drills_in_and_back() {
    let (mut app, mut ui, disk) = env("drill");
    usage(&mut app, &mut ui, &disk, "Treemap");
    assert!(app.status.starts_with("Scanning"), "{:?}", app.status);
    wait_scan(&mut app, &mut ui);
    let (mode, trail, size) = fs(&mut app).shown_for_test().unwrap();
    assert_eq!((mode, trail.len()), (Mode::Treemap, 0));
    assert!(size >= 710_000, "all files counted: {size}");
    assert!(app.status.contains("files"), "{:?}", app.status);
    // `big` is the largest tile: the first one laid out, in the top left of the picture
    frame(&mut app, &mut ui, &[Event::MouseMove(v2(200.0, 200.0))]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    let (_, trail, size) = fs(&mut app).shown_for_test().unwrap();
    assert_eq!(trail, [0], "went into the biggest folder");
    assert!(size >= 600_000 && size < 700_000, "{size}");
    frame(&mut app, &mut ui, &[Event::Key(Key::Backspace, Mods::default())]);
    assert_eq!(fs(&mut app).shown_for_test().unwrap().1.len(), 0, "Backspace goes up");
    frame(&mut app, &mut ui, &[Event::Key(Key::Escape, Mods::default())]);
    assert_eq!(fs(&mut app).state_for_test(), (false, false), "Esc closes");
}

#[test]
fn bubbles_mode_and_open_here_take_the_tab_to_the_folder() {
    let (mut app, mut ui, disk) = env("open");
    usage(&mut app, &mut ui, &disk, "Bubbles");
    wait_scan(&mut app, &mut ui);
    assert_eq!(fs(&mut app).shown_for_test().unwrap().0, Mode::Bubbles);
    // go into the biggest bubble: it is in the middle of the cluster; find it by trying the centre of the area
    frame(&mut app, &mut ui, &[Event::MouseMove(v2(600.0, 440.0))]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    let at_big = fs(&mut app).shown_for_test().unwrap().1.len();
    // the "Open here" button is the second from the right of the header
    let (dw, dh) = ((W as f32 - 60.0).min(1500.0), H as f32 - 60.0);
    let (body_x, body_y) = ((W as f32 - dw) / 2.0 + 14.0, (H as f32 - dh) / 2.0 + 44.0 + 14.0);
    let right = body_x + dw - 28.0;
    let open_here = v2(right - 2.0 * 98.0 + 46.0, body_y + 15.0);
    frame(&mut app, &mut ui, &[Event::MouseMove(open_here)]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    settle(&mut app);
    let dir = app.tabs[app.active].model.dir.clone();
    assert!(dir == disk || dir == disk.join("big"), "tab went to {dir:?} (trail depth {at_big})");
    assert_eq!(dir == disk.join("big"), at_big == 1);
}

#[test]
fn cancel_leaves_nothing_on_screen() {
    let (mut app, mut ui, disk) = env("cancel");
    usage(&mut app, &mut ui, &disk, "Treemap");
    if fs(&mut app).state_for_test().0 {
        frame(&mut app, &mut ui, &[Event::Key(Key::Escape, Mods::default())]);
        assert_eq!(fs(&mut app).state_for_test(), (false, false));
    }
}

fn click(app: &mut App, ui: &mut Ui, p: Vec2) {
    frame(app, ui, &[Event::MouseMove(p)]);
    frame(app, ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
}

/// The header buttons, counted from the right: 0 Close, 1 Open here, 2 Rescan.
fn header_button(k: usize) -> Vec2 {
    let (dw, dh) = ((W as f32 - 60.0).min(1500.0), H as f32 - 60.0);
    let (body_x, body_y) = ((W as f32 - dw) / 2.0 + 14.0, (H as f32 - dh) / 2.0 + 44.0 + 14.0);
    v2(body_x + dw - 28.0 - (k as f32 + 1.0) * 98.0 + 46.0, body_y + 15.0)
}

fn close(app: &mut App, ui: &mut Ui) {
    frame(app, ui, &[Event::Key(Key::Escape, Mods::default())]);
    assert_eq!(fs(app).state_for_test(), (false, false));
}

fn shown_size(app: &mut App) -> u64 { fs(app).shown_for_test().unwrap().2 }

#[test]
fn reopening_a_folder_shows_the_kept_scan_at_once() {
    let (mut app, mut ui, disk) = env("kept");
    usage(&mut app, &mut ui, &disk, "Treemap");
    wait_scan(&mut app, &mut ui);
    let before = shown_size(&mut app);
    close(&mut app, &mut ui);
    std::fs::write(disk.join("new"), vec![1u8; 500_000]).unwrap();
    usage(&mut app, &mut ui, &disk, "Bubbles");
    // no scan thread, no waiting: the panel is up in the frame of the click
    assert_eq!(fs(&mut app).state_for_test(), (false, true));
    assert_eq!(shown_size(&mut app), before, "the picture is the old scan, not a new walk");
    assert_eq!(fs(&mut app).shown_for_test().unwrap().0, Mode::Bubbles, "in the mode asked for");
}

#[test]
fn a_restart_reads_the_scan_from_disk() {
    let (mut app, mut ui, disk) = env("disk");
    let cache = disk.parent().unwrap().join("cache");
    usage(&mut app, &mut ui, &disk, "Treemap");
    wait_scan(&mut app, &mut ui);
    let before = shown_size(&mut app);
    close(&mut app, &mut ui);
    assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1, "the scan was written to the cache folder");
    std::fs::write(disk.join("new"), vec![1u8; 500_000]).unwrap();
    // a fresh module (what a restart gives) knows nothing in memory
    fs(&mut app).set_cache_dir_for_test(Some(cache));
    usage(&mut app, &mut ui, &disk, "Treemap");
    wait_scan(&mut app, &mut ui);
    assert_eq!(shown_size(&mut app), before, "the file added since is not in it: nothing was walked");
}

#[test]
fn rescan_walks_the_folder_again() {
    let (mut app, mut ui, disk) = env("rescan");
    usage(&mut app, &mut ui, &disk, "Treemap");
    wait_scan(&mut app, &mut ui);
    let before = shown_size(&mut app);
    std::fs::write(disk.join("new"), vec![1u8; 500_000]).unwrap();
    click(&mut app, &mut ui, header_button(2));
    wait_scan(&mut app, &mut ui);
    assert!(shown_size(&mut app) >= before + 500_000, "now includes the new file");
    // and the new picture is the one kept
    close(&mut app, &mut ui);
    usage(&mut app, &mut ui, &disk, "Treemap");
    assert!(shown_size(&mut app) >= before + 500_000);
}

#[test]
fn a_folder_below_a_scanned_one_needs_no_scan() {
    let (mut app, mut ui, disk) = env("below");
    let cache = disk.parent().unwrap().join("cache");
    usage(&mut app, &mut ui, &disk, "Treemap");
    wait_scan(&mut app, &mut ui);
    let whole = shown_size(&mut app);
    close(&mut app, &mut ui);
    let big = disk.join("big");
    // from memory
    usage(&mut app, &mut ui, &big, "Treemap");
    assert_eq!(fs(&mut app).state_for_test(), (false, true), "answered without a scan");
    let (_, trail, size) = fs(&mut app).shown_for_test().unwrap();
    assert_eq!(trail.len(), 1, "it is on show as a folder inside the scan of its parent");
    assert!(size >= 600_000 && size < whole);
    // and from disk
    close(&mut app, &mut ui);
    fs(&mut app).set_cache_dir_for_test(Some(cache));
    usage(&mut app, &mut ui, &big, "Treemap");
    wait_scan(&mut app, &mut ui);
    assert_eq!(fs(&mut app).shown_for_test().unwrap().1.len(), 1);
    // Backspace goes up to the folder that was scanned
    frame(&mut app, &mut ui, &[Event::Key(Key::Backspace, Mods::default())]);
    assert_eq!(fs(&mut app).shown_for_test().unwrap().1.len(), 0);
    assert_eq!(shown_size(&mut app), whole);
}

#[test]
fn of_two_kept_scans_the_nearer_one_answers() {
    let (mut app, mut ui, disk) = env("nearer");
    let big = disk.join("big");
    usage(&mut app, &mut ui, &disk, "Treemap");
    wait_scan(&mut app, &mut ui);
    close(&mut app, &mut ui);
    // open big from the scan of its parent, then walk big itself: now both are kept
    usage(&mut app, &mut ui, &big, "Treemap");
    click(&mut app, &mut ui, header_button(2));
    wait_scan(&mut app, &mut ui);
    close(&mut app, &mut ui);
    usage(&mut app, &mut ui, &big, "Treemap");
    assert_eq!(fs(&mut app).shown_for_test().unwrap().1.len(), 0, "big's own scan, not the one of its parent");
}
