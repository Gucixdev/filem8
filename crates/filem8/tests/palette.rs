//! Ctrl+K goes to a folder you have been to, Ctrl+Shift+P runs a command; both close with Esc and leave the window alone.
use filem8::app::App;
use fm8_ui::*;
use std::path::PathBuf;

struct Env { root: PathBuf, ui: Ui, t: f64 }

fn env(tag: &str) -> Env {
    let root = std::env::temp_dir().join(format!("fm8-pal-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["home", "work/alpha", "work/beta", "music/album"] { std::fs::create_dir_all(root.join(d)).unwrap(); }
    Env { root: std::fs::canonicalize(root).unwrap(), ui: Ui::new(Theme::dark()), t: 0.0 }
}

const NONE: Mods = Mods { ctrl: false, shift: false, alt: false };

impl Env {
    fn app(&self) -> App { App::new_in(self.root.join("home"), Some(self.root.join("cfg")), None, false) }
    fn frame(&mut self, app: &mut App, ev: &[Event]) -> soft::Framebuffer {
        self.t += 0.1;
        let t = self.t;
        let fb = render_frame(&mut self.ui, 1000, 600, 1.0, t, ev, |ui| app.build(ui));
        app.tick();
        fb
    }
    fn chord(&mut self, app: &mut App, c: char, shift: bool) { self.frame(app, &[Event::Key(Key::Char(c), Mods { ctrl: true, shift, alt: false })]); }
    fn type_text(&mut self, app: &mut App, s: &str) { self.frame(app, &[Event::Text(s.into())]); }
    fn key(&mut self, app: &mut App, k: Key) { self.frame(app, &[Event::Key(k, NONE)]); }
    fn visit(&mut self, app: &mut App, rel: &str) { app.goto(self.root.join(rel), true); self.frame(app, &[]); }
    fn here(app: &App) -> PathBuf { app.tabs[app.active].model.dir.clone() }
}

#[test]
fn ctrl_k_goes_to_a_visited_folder_chosen_by_a_few_letters() {
    let mut e = env("jump");
    let mut app = e.app();
    e.visit(&mut app, "work/alpha");
    e.visit(&mut app, "music/album");
    e.visit(&mut app, "home");
    e.chord(&mut app, 'k', false);
    assert!(app.palette.is_some(), "Ctrl+K opens it");
    assert_eq!(app.palette.as_ref().unwrap().query, "", "the shortcut itself types nothing");
    e.type_text(&mut app, "walp");
    e.key(&mut app, Key::Enter);
    assert!(app.palette.is_none());
    assert_eq!(Env::here(&app), e.root.join("work/alpha"));
    assert_eq!(app.tabs[0].back.last(), Some(&e.root.join("home")), "the jump is in the back history");
}

#[test]
fn the_folder_you_are_in_is_not_offered_and_unvisited_ones_are_not_either() {
    let mut e = env("offers");
    let mut app = e.app();
    e.visit(&mut app, "work/alpha");
    e.chord(&mut app, 'k', false);
    let names: Vec<String> = app.palette_folders();
    assert!(names.iter().all(|n| !n.ends_with("work/alpha")), "{names:?}");
    assert!(names.iter().any(|n| n.ends_with("/home")), "the folder the session started in: {names:?}");
    assert!(!names.iter().any(|n| n.ends_with("beta")), "never visited: {names:?}");
}

#[test]
fn arrows_choose_and_wrap_and_esc_closes_without_moving() {
    let mut e = env("arrows");
    let mut app = e.app();
    e.visit(&mut app, "work/alpha");
    e.visit(&mut app, "work/beta");
    e.visit(&mut app, "music/album");
    e.chord(&mut app, 'k', false);
    let n = app.palette_folders().len();
    assert!(n >= 3);
    e.key(&mut app, Key::Up);
    assert_eq!(app.palette.as_ref().unwrap().sel, n - 1, "Up from the first goes to the last");
    e.key(&mut app, Key::Down);
    assert_eq!(app.palette.as_ref().unwrap().sel, 0);
    e.key(&mut app, Key::Down);
    assert_eq!(app.palette.as_ref().unwrap().sel, 1);
    e.type_text(&mut app, "a");
    assert_eq!(app.palette.as_ref().unwrap().sel, 0, "a new query starts at the best match again");
    let here = Env::here(&app);
    e.key(&mut app, Key::Escape);
    assert!(app.palette.is_none());
    assert_eq!(Env::here(&app), here);
    e.key(&mut app, Key::Backspace);
    assert_ne!(Env::here(&app), here, "after Esc the window gets its keys back (Backspace = back/up)");
}

#[test]
fn typing_in_the_box_does_not_reach_the_window_behind_it() {
    let mut e = env("isolated");
    let mut app = e.app();
    e.visit(&mut app, "work/alpha");
    let hidden_before = app.tabs[0].model.show_hidden;
    let tabs = app.tabs.len();
    e.chord(&mut app, 'k', false);
    e.type_text(&mut app, "h");
    e.chord(&mut app, 'h', false);
    e.chord(&mut app, 't', false);
    e.chord(&mut app, 'w', false);
    e.key(&mut app, Key::Backspace);
    assert!(app.palette.is_some());
    assert_eq!(app.tabs[0].model.show_hidden, hidden_before);
    assert_eq!((app.tabs.len(), Env::here(&app)), (tabs, e.root.join("work/alpha")));
}

#[test]
fn ctrl_shift_p_runs_a_command_found_by_a_few_letters() {
    let mut e = env("cmd");
    let mut app = e.app();
    e.chord(&mut app, 'p', true);
    assert!(app.palette.as_ref().is_some_and(|p| p.commands));
    e.type_text(&mut app, "nwtab");
    e.key(&mut app, Key::Enter);
    assert_eq!(app.tabs.len(), 2, "New tab ran");
    e.chord(&mut app, 'p', true);
    e.type_text(&mut app, "hidden");
    e.key(&mut app, Key::Enter);
    assert!(app.tabs[app.active].model.show_hidden, "Show or hide hidden files ran on the active tab");
    e.chord(&mut app, 'p', true);
    e.type_text(&mut app, "qqqq");
    e.key(&mut app, Key::Enter);
    assert!(app.palette.is_some(), "nothing matches, Enter does nothing and the box stays");
    e.key(&mut app, Key::Escape);
    assert!(app.palette.is_none());
}

#[test]
fn what_you_visited_is_still_there_next_time_and_a_window_without_config_writes_nothing() {
    let mut e = env("persist");
    let mut app = e.app();
    e.visit(&mut app, "music/album");
    assert!(e.root.join("cfg/visited.tsv").exists());
    let mut again = e.app();
    e.chord(&mut again, 'k', false);
    let names = again.palette_folders();
    assert!(names.iter().any(|n| n.ends_with("music/album")), "{names:?}");
    let mut bare = App::new_in(e.root.join("home"), None, None, false);
    e.visit(&mut bare, "work/beta");
    assert!(!e.root.join("visited.tsv").exists());
}

#[test]
fn the_box_is_drawn_over_the_window() {
    let mut e = env("look");
    let mut app = e.app();
    e.visit(&mut app, "work/alpha");
    e.visit(&mut app, "music/album");
    let plain = e.frame(&mut app, &[]);
    e.chord(&mut app, 'k', false);
    let open = e.frame(&mut app, &[]);
    assert!(open.diff(&plain, 2) > 5000, "something big appeared");
    if let Ok(dir) = std::env::var("FM8_LOOK") { open.save_png(&std::path::Path::new(&dir).join("palette.png")).unwrap(); }
}
