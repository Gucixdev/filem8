//! Modules: a module can be left out of the build or switched off, and the core stays.
use filem8::app::App;
use fm8_ui::*;
use std::path::PathBuf;

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fm8-mod-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("people.csv"), "name,age\nAda,36\n").unwrap();
    d
}

fn names(app: &mut App, d: &std::path::Path) -> Vec<String> { app.wheel_labels_for_test(d.join("people.csv")).into_iter().map(|(l, _)| l).collect() }

const CORE: [&str; 6] = ["Open", "Copy", "Cut", "Rename", "Trash", "View"];

#[test]
fn the_core_wheel_is_there_whatever_the_modules_do() {
    let d = dir("core");
    let mut app = App::new_in(d.clone(), None, None, false);
    let n = names(&mut app, &d);
    for c in CORE { assert!(n.iter().any(|x| x == c), "{c} missing from {n:?}"); }
    for i in 0..app.modules.len() { app.set_module(i, false); }
    assert_eq!(names(&mut app, &d), CORE, "everything off is the plain file manager");
}

#[cfg(feature = "conversions")]
#[test]
fn switching_the_conversions_module_off_and_on_takes_its_groups_out_of_the_wheel_and_back() {
    let d = dir("toggle");
    let mut app = App::new_in(d.clone(), None, None, false);
    app.set_tools_for_test(fm8_convert::Tools::detect());
    let i = app.modules.iter().position(|m| m.id() == "conversions").expect("compiled in");
    assert!(app.module_on(i), "on by default");
    let on = names(&mut app, &d);
    assert!(on.contains(&"Convert".to_string()) && on.contains(&"Pack".to_string()), "{on:?}");
    app.set_module(i, false);
    let off = names(&mut app, &d);
    assert!(!off.contains(&"Convert".to_string()) && !off.contains(&"Pack".to_string()) && !off.contains(&"Picture".to_string()), "{off:?}");
    app.set_module(i, true);
    assert_eq!(names(&mut app, &d), on);
}

#[cfg(feature = "conversions")]
#[test]
fn the_choice_is_saved_and_read_back_at_the_next_start() {
    let d = dir("saved");
    let cfg = d.join("cfg");
    std::fs::create_dir_all(&cfg).unwrap();
    {
        let mut app = App::new_in(d.clone(), Some(cfg.clone()), None, false);
        let i = app.modules.iter().position(|m| m.id() == "conversions").unwrap();
        app.set_module(i, false);
    }
    let text = std::fs::read_to_string(cfg.join("settings")).unwrap();
    assert!(text.contains("mod.conversions = false"), "{text}");
    let app = App::new_in(d, Some(cfg), None, false);
    let i = app.modules.iter().position(|m| m.id() == "conversions").unwrap();
    assert!(!app.module_on(i));
}

#[test]
fn the_modules_page_of_the_settings_draws() {
    let d = dir("page");
    let mut app = App::new_in(d, None, None, false);
    app.open_settings();
    app.settings.as_mut().unwrap().section = 5;
    let mut ui = Ui::new(Theme::dark());
    let fb = render_frame(&mut ui, 1000, 700, 1.0, 0.0, &[], |ui| app.build(ui));
    assert!(fb.px.chunks(4).any(|p| p[0] != fb.px[0]), "something is drawn");
    assert!(app.settings.is_some(), "the panel stays open");
}
