//! Closed tabs come back with Ctrl+Shift+T; the tabs of a session come back on the next start.
use filem8::app::App;
use fm8_ui::*;
use std::path::{Path, PathBuf};

struct Env { root: PathBuf, ui: Ui, t: f64 }

fn env(tag: &str) -> Env {
    let root = std::env::temp_dir().join(format!("fm8-tabs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["a", "b", "c"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    Env { root, ui: Ui::new(Theme::dark()), t: 0.0 }
}

impl Env {
    fn app(&self, start: &str) -> App { App::new_in(self.root.join(start), Some(self.root.join("cfg")), None, false) }
    fn frame(&mut self, app: &mut App, ev: &[Event]) {
        self.t += 0.1;
        let t = self.t;
        render_frame(&mut self.ui, 1000, 600, 1.0, t, ev, |ui| app.build(ui));
    }
    fn key(&mut self, app: &mut App, c: char, shift: bool) { self.frame(app, &[Event::Key(Key::Char(c), Mods { ctrl: true, shift, alt: false })]); }
    fn dirs(app: &App) -> Vec<String> { app.tabs.iter().map(|t| t.model.dir.file_name().unwrap().to_string_lossy().into_owned()).collect() }
}

fn name(p: &Path) -> String { p.file_name().unwrap().to_string_lossy().into_owned() }

#[test]
fn ctrl_shift_t_brings_closed_tabs_back_latest_first() {
    let mut e = env("reopen");
    let mut app = e.app("a");
    app.new_tab(e.root.join("b"));
    app.new_tab(e.root.join("c"));
    e.key(&mut app, 'w', false); // closes c
    e.key(&mut app, 'w', false); // closes b
    assert_eq!(Env::dirs(&app), ["a"]);
    e.key(&mut app, 't', true);
    assert_eq!((Env::dirs(&app), name(&app.tabs[app.active].model.dir)), (vec!["a".into(), "b".into()], "b".into()), "b was closed last, comes back first, and is the tab on show");
    e.key(&mut app, 't', true);
    assert_eq!(Env::dirs(&app), ["a", "b", "c"]);
    e.key(&mut app, 't', true);
    assert_eq!(Env::dirs(&app).len(), 3, "nothing left to reopen: nothing happens");
    assert!(app.status.contains("No closed tab"), "{}", app.status);
}

#[test]
fn the_last_tab_is_not_closed_and_so_not_remembered() {
    let mut e = env("last");
    let mut app = e.app("a");
    e.key(&mut app, 'w', false);
    assert_eq!(Env::dirs(&app), ["a"]);
    e.key(&mut app, 't', true);
    assert_eq!(Env::dirs(&app), ["a"], "no phantom second tab");
}

#[test]
fn a_folder_that_is_gone_is_passed_over() {
    let mut e = env("gone");
    let mut app = e.app("a");
    app.new_tab(e.root.join("b"));
    app.new_tab(e.root.join("c"));
    e.key(&mut app, 'w', false);
    e.key(&mut app, 'w', false);
    // b was closed last and is gone: c is the one that comes back
    std::fs::remove_dir(e.root.join("b")).unwrap();
    e.key(&mut app, 't', true);
    assert_eq!(Env::dirs(&app), ["a", "c"]);
}

#[test]
fn only_twenty_closed_tabs_are_kept() {
    let mut e = env("cap");
    let mut app = e.app("a");
    for i in 0..25 { let d = e.root.join(format!("d{i}")); std::fs::create_dir_all(&d).unwrap(); app.new_tab(d); }
    for _ in 0..25 { e.key(&mut app, 'w', false); }
    for _ in 0..30 { e.key(&mut app, 't', true); }
    assert_eq!(app.tabs.len(), 1 + 20);
    // d24 was closed first and d0 last: the five closed earliest are the ones dropped
    let d = Env::dirs(&app);
    assert!(d.contains(&"d0".to_string()) && d.contains(&"d19".to_string()) && !d.contains(&"d20".to_string()) && !d.contains(&"d24".to_string()), "{d:?}");
}

#[test]
fn the_tabs_of_a_session_come_back_with_the_active_one() {
    let mut e = env("session");
    let mut app = e.app("a");
    app.new_tab(e.root.join("b"));
    app.new_tab(e.root.join("c"));
    app.active = 1;
    app.tick();
    let mut next = e.app("a");
    assert_eq!(Env::dirs(&next), ["a"], "a fresh start is one tab until restore_session is asked for");
    assert!(next.restore_session());
    assert_eq!((Env::dirs(&next), next.active), (vec!["a".into(), "b".into(), "c".into()], 1));
    e.frame(&mut next, &[]);
}

#[test]
fn folders_gone_since_are_left_out_and_the_active_tab_is_the_nearest_left() {
    let mut e = env("partial");
    let mut app = e.app("a");
    app.new_tab(e.root.join("b"));
    app.new_tab(e.root.join("c"));
    app.active = 1; // b
    app.tick();
    std::fs::remove_dir(e.root.join("b")).unwrap();
    let mut next = e.app("a");
    assert!(next.restore_session());
    assert_eq!(Env::dirs(&next), ["a", "c"]);
    assert_eq!(next.active, 1, "b is gone, the one after it is on show");
    std::fs::remove_dir(e.root.join("a")).unwrap();
    std::fs::remove_dir(e.root.join("c")).unwrap();
    let mut none = e.app("b_missing_start_is_fine");
    assert!(!none.restore_session(), "nothing left to restore");
}

#[test]
fn the_setting_switches_it_off() {
    let mut e = env("off");
    let mut app = e.app("a");
    app.prefs.set("restore_session", "false");
    app.new_tab(e.root.join("b"));
    app.tick();
    assert!(!e.root.join("cfg/session").exists(), "nothing written");
    app.prefs.set("restore_session", "true");
    app.tick();
    assert!(e.root.join("cfg/session").exists());
    let mut next = e.app("a");
    next.prefs.set("restore_session", "false");
    assert!(!next.restore_session());
}

#[test]
fn when_the_active_tab_and_all_after_it_are_gone_the_last_survivor_is_on_show() {
    let mut e = env("tail");
    let mut app = e.app("a");
    app.new_tab(e.root.join("b"));
    app.new_tab(e.root.join("c"));
    app.tick();
    std::fs::remove_dir(e.root.join("c")).unwrap();
    let mut next = e.app("a");
    assert!(next.restore_session());
    assert_eq!((Env::dirs(&next), next.active), (vec!["a".into(), "b".into()], 1));
}

#[test]
fn the_session_file_is_written_when_the_tabs_change_not_on_every_tick() {
    let mut e = env("once");
    let mut app = e.app("a");
    app.new_tab(e.root.join("b"));
    app.tick();
    let f = e.root.join("cfg/session");
    assert!(f.exists());
    std::fs::remove_file(&f).unwrap();
    app.tick();
    assert!(!f.exists(), "same tabs, nothing to write");
    app.new_tab(e.root.join("c"));
    app.tick();
    assert!(f.exists());
}
