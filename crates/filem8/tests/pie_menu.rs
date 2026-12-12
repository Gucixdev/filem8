//! The right-click wheel: what it offers, and that picking a conversion makes the file on a worker thread.
use filem8::app::App;
use fm8_ui::*;
use std::f32::consts::TAU;
use std::path::PathBuf;

const W: u32 = 1000;
const H: u32 = 600;
const C: Vec2 = Vec2 { x: 500.0, y: 300.0 };
const HUB: f32 = 40.0;
const RING: f32 = 72.0;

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

fn csv_app(tag: &str) -> (App, Ui, PathBuf) {
    let d = tmp(tag);
    std::fs::write(d.join("people.csv"), "name,age\nAda,36\n").unwrap();
    let mut app = App::new_in(d.clone(), None, None, false);
    app.set_tools_for_test(fm8_convert::Tools::none());
    let mut ui = Ui::new(Theme::dark());
    settle(&mut app);
    frame(&mut app, &mut ui, &[]);
    (app, ui, d)
}

#[test]
fn a_right_click_wheel_converts_on_a_worker_and_leaves_the_source() {
    let (mut app, mut ui, d) = csv_app("conv");
    let opts = fm8_convert::options(&[d.join("people.csv")], &fm8_convert::Tools::none());
    let j = opts.iter().position(|o| o.target.ext == "json").expect("csv offers json");
    let m = opts.len();
    // the file's wheel: Open Copy Cut Paste Rename Trash Convert View, so Convert is item 6 of 8
    app.open_wheel_for_test(d.join("people.csv"), C);
    frame(&mut app, &mut ui, &[Event::MouseMove(C)]);
    let parent = TAU / 8.0 * 6.0;
    frame(&mut app, &mut ui, &[Event::MouseMove(at(HUB + RING / 2.0, parent))]);
    let step = TAU / m.max(8) as f32;
    let a = parent + (j as f32 - (m as f32 - 1.0) / 2.0) * step;
    frame(&mut app, &mut ui, &[Event::MouseMove(at(HUB + RING * 1.5, a))]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    assert!(app.status.contains("Working"), "{:?}", app.status);
    settle(&mut app);
    for _ in 0..200 { if !app.transfers_active() { break; } app.tick(); std::thread::sleep(std::time::Duration::from_millis(5)); }
    let out = std::fs::read_to_string(d.join("people.json")).expect("the converted file");
    assert!(out.contains("\"Ada\""), "{out}");
    assert!(d.join("people.csv").exists(), "the source stays");
    assert!(app.status.starts_with("Made people.json"), "{:?}", app.status);
}

#[test]
fn a_file_with_no_converter_has_no_convert_item() {
    let d = tmp("none");
    std::fs::write(d.join("a.xyz"), "x").unwrap();
    let mut app = App::new_in(d.clone(), None, None, false);
    app.set_tools_for_test(fm8_convert::Tools::none());
    let mut ui = Ui::new(Theme::dark());
    settle(&mut app);
    app.open_wheel_for_test(d.join("a.xyz"), C);
    frame(&mut app, &mut ui, &[Event::MouseMove(C)]);
    // Open Copy Cut Paste Rename Trash View: seven items, the eighth slot (angle 7/8) is empty
    frame(&mut app, &mut ui, &[Event::MouseMove(at(HUB + RING / 2.0, TAU / 8.0 * 7.0))]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    assert!(app.status.is_empty(), "nothing was picked: {:?}", app.status);
    // slot 6 is View and opens the viewer
    app.open_wheel_for_test(d.join("a.xyz"), C);
    frame(&mut app, &mut ui, &[Event::MouseMove(C)]);
    frame(&mut app, &mut ui, &[Event::MouseMove(at(HUB + RING / 2.0, TAU / 8.0 * 6.0))]);
    frame(&mut app, &mut ui, &[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]);
    assert!(app.viewer_open(), "slot 6 is View");
}
