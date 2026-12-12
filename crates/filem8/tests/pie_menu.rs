//! The right-click wheel: what it offers, and that picking a conversion makes the file on a worker thread.
#![cfg(feature = "conversions")]
use filem8::app::App;
use fm8_ui::*;
use std::f32::consts::TAU;
use std::path::PathBuf;

const W: u32 = 1000;
const H: u32 = 600;
const C: Vec2 = Vec2 { x: 500.0, y: 300.0 };
const HUB: f32 = PIE_HUB;
const RING: f32 = PIE_RING;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fm8-pie-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn at(r: f32, a: f32) -> Vec2 { v2(C.x + r * a.sin(), C.y - r * a.cos()) }

fn frame(app: &mut App, ui: &mut Ui, ev: &[Event]) -> soft::Framebuffer { render_frame(ui, W, H, 1.0, 0.0, ev, |ui| app.build(ui)) }

fn settle(app: &mut App) {
    for _ in 0..600 {
        app.tick();
        if !app.tabs[app.active].model.loading && !app.transfers_active() { break; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.tick();
}

fn app_in(tag: &str, files: &[&str], tools: fm8_convert::Tools) -> (App, Ui, PathBuf) {
    let d = tmp(tag);
    for f in files { std::fs::write(d.join(f), "name,age\nAda,36\n").unwrap(); }
    let mut app = App::new_in(d.clone(), None, None, false);
    app.set_tools_for_test(tools);
    let mut ui = Ui::new(Theme::dark());
    settle(&mut app);
    frame(&mut app, &mut ui, &[]);
    (app, ui, d)
}

/// Where the item called `label` sits: its angle, and the angle of choice `kid` of its sub-wheel.
fn angles(app: &mut App, path: &PathBuf, label: &str, kid: Option<&str>) -> (f32, Option<f32>) {
    let items = app.wheel_labels_for_test(path.clone());
    let n = items.len();
    assert!(n <= PIE_FIRST_RING, "one ring in these tests");
    let i = items.iter().position(|(l, _)| l == label).unwrap_or_else(|| panic!("no {label} in {items:?}"));
    let parent = TAU / n as f32 * i as f32;
    let sub = kid.map(|k| {
        let kids = &items[i].1;
        let (j, m) = (kids.iter().position(|x| x == k).unwrap_or_else(|| panic!("no {k} in {kids:?}")), kids.len());
        parent + (j as f32 - (m as f32 - 1.0) / 2.0) * (TAU / m.max(8) as f32)
    });
    (parent, sub)
}

/// Open the wheel on `path`, hover the item, walk straight out to the choice and click it.
fn pick(app: &mut App, ui: &mut Ui, path: &PathBuf, label: &str, kid: &str) {
    let (parent, sub) = angles(app, path, label, Some(kid));
    app.open_wheel_for_test(path.clone(), C);
    frame(app, ui, &[Event::MouseMove(C)]);
    // the way out passes every radius between the item and its choices: none of it may close the sub-wheel
    for r in [0.5, 0.9, 1.05, 1.3] { frame(app, ui, &[Event::MouseMove(at(HUB + RING * r, parent))]); }
    frame(app, ui, &[Event::MouseMove(at(HUB + RING * 1.5, sub.unwrap()))]);
    frame(app, ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
}

fn wait_jobs(app: &mut App) {
    for _ in 0..600 { if !app.transfers_active() { break; } app.tick(); std::thread::sleep(std::time::Duration::from_millis(5)); }
    settle(app);
}

#[test]
fn a_right_click_wheel_converts_on_a_worker_and_leaves_the_source() {
    let (mut app, mut ui, d) = app_in("conv", &["people.csv"], fm8_convert::Tools::none());
    pick(&mut app, &mut ui, &d.join("people.csv"), "Convert", "JSON");
    assert!(app.status.contains("Working"), "{:?}", app.status);
    wait_jobs(&mut app);
    let out = std::fs::read_to_string(d.join("people.json")).expect("the converted file");
    assert!(out.contains("\"Ada\""), "{out}");
    assert!(d.join("people.csv").exists(), "the source stays");
    assert!(app.status.starts_with("Made people.json"), "{:?}", app.status);
}

#[test]
fn the_wheel_can_pack_a_file_into_every_archive_format_that_is_installed() {
    let tools = fm8_convert::Tools::detect();
    let want: Vec<_> = fm8_convert::pack_options(&[PathBuf::from("x")], &tools).iter().map(|f| f.label).collect();
    if want.is_empty() { eprintln!("SKIPPED: no archiver installed"); return; }
    let (mut app, mut ui, d) = app_in("pack", &["people.csv"], tools);
    let items = app.wheel_labels_for_test(d.join("people.csv"));
    let kids = &items.iter().find(|(l, _)| l == "Pack").expect("a Pack item").1;
    assert_eq!(kids, &want.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    pick(&mut app, &mut ui, &d.join("people.csv"), "Pack", "ZIP");
    wait_jobs(&mut app);
    assert!(d.join("people.zip").metadata().unwrap().len() > 0, "{:?}", app.status);
    assert!(app.status.starts_with("Made people.zip"), "{:?}", app.status);
}

#[test]
fn view_is_a_slot_of_the_same_ring_and_does_not_sit_between_an_item_and_its_choices() {
    let (mut app, _ui, d) = app_in("ring", &["a.csv"], fm8_convert::Tools::detect());
    let items = app.wheel_labels_for_test(d.join("a.csv"));
    let names: Vec<_> = items.iter().map(|(l, _)| l.as_str()).collect();
    assert!(names.contains(&"View") && names.contains(&"Convert"), "{names:?}");
    assert!(names.len() <= PIE_FIRST_RING, "everything on the first ring: {names:?}");
}

#[test]
fn a_file_with_no_converter_has_only_the_plain_items() {
    let (mut app, mut ui, d) = app_in("none", &["a.xyz"], fm8_convert::Tools::none());
    let items = app.wheel_labels_for_test(d.join("a.xyz"));
    assert_eq!(items.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), ["Open", "Copy", "Cut", "Rename", "Trash", "View"]);
    app.open_wheel_for_test(d.join("a.xyz"), C);
    frame(&mut app, &mut ui, &[Event::MouseMove(C)]);
    // slots are 60 degrees wide now: View is the last, 5 of 6; an angle between Trash and View picks neither alone
    let (view, _) = angles(&mut app, &d.join("a.xyz"), "View", None);
    frame(&mut app, &mut ui, &[Event::MouseMove(at(HUB + RING / 2.0, view))]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    assert!(app.viewer_open(), "View opens the viewer");
}
