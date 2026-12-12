//! Filesystem module: where the space went. "Usage" in the wheel of a folder (or of empty space, for the folder you
//! are in) scans it on a worker thread and opens a panel with a treemap or bubbles of the folder's contents; a click
//! on a folder goes into it, Backspace or a crumb goes back, "Open here" takes the file manager there.
//! Scanning and layout are in `fm8-usage`; this file is the panel and the plumbing.
//!
//! A finished scan is kept: in memory while the app runs (so closing and reopening is instant) and on disk under the
//! user's cache folder (so it survives a restart). A scan of a folder answers for the folders below it. The panel says
//! how old the picture is and has a Rescan button; nothing is rescanned on its own.
use super::{Group, Module};
use fm8_core::class::{classify_name, Class};
use fm8_core::listing::human_size;
use fm8_ui::*;
use fm8_usage::{bubbles, cache, scan, treemap, Node, Opts, Progress, R};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const USAGE: usize = 0;
/// bubbles drawn at one level; the rest are one grey bubble
const BUBBLES: usize = 48;
/// a tile smaller than this (px) is not drawn or clickable
const MIN_TILE: f32 = 3.0;
/// scans kept in memory
const KEEP_SCANS: usize = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Treemap, Bubbles }

struct Scanning { path: PathBuf, prog: Arc<Progress>, rx: Receiver<Done>, mode: Mode }

/// What the worker hands back: a tree for `root` taken at `at`, and where the folder asked for is in it.
struct Done { root: PathBuf, tree: Node, trail: Vec<usize>, at: u64 }

/// A scan kept in memory.
struct Kept { root: PathBuf, tree: Arc<Node>, at: u64 }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// `$XDG_CACHE_HOME/filem8/usage`, else `~/.cache/filem8/usage`; none when neither is known.
fn default_cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("filem8/usage"))
}

/// One thing in the layout: the child it stands for (`None` for the folded rest) and where it is.
#[derive(Clone, Copy)]
struct Tile { child: Option<usize>, r: R, round: bool }

struct Shown {
    root: PathBuf,
    tree: Arc<Node>,
    /// when the scan was taken (unix seconds)
    at: u64,
    /// child indices from the root down to the folder on show
    trail: Vec<usize>,
    mode: Mode,
    /// the layout of the folder on show, for this size of area
    cache: Option<((Vec<usize>, Mode, u32, u32), Vec<Tile>)>,
}

#[derive(Default)]
pub struct Filesystem { scanning: Option<Scanning>, shown: Option<Shown>, kept: Vec<Kept>, cache_dir: Option<PathBuf> }

impl Filesystem {
    pub fn new() -> Filesystem { Filesystem { cache_dir: default_cache_dir(), ..Filesystem::default() } }

    /// Show a scan from memory if there is one for this folder or above it.
    fn from_memory(&mut self, path: &Path, mode: Mode) -> Option<String> {
        let (k, trail) = self.kept.iter().filter(|k| path.starts_with(&k.root)).filter_map(|k| Some((k, cache::descend(&k.tree, path.strip_prefix(&k.root).ok()?)?))).max_by_key(|(k, _)| k.root.as_os_str().len())?;
        let status = report(path, &k.tree, &trail, k.at);
        self.shown = Some(Shown { root: k.root.clone(), tree: k.tree.clone(), at: k.at, trail, mode, cache: None });
        Some(status)
    }

    /// Scan on a worker thread, after looking in the disk cache unless `force`.
    fn start(&mut self, path: PathBuf, mode: Mode, force: bool) -> String {
        let prog = Arc::new(Progress::default());
        let (tx, rx) = channel();
        let (p, root, dir) = (prog.clone(), path.clone(), self.cache_dir.clone());
        // a deep tree recurses deep: give the worker room, and keep the disk work off the window's thread
        let spawned = std::thread::Builder::new().name("usage-scan".into()).stack_size(64 << 20).spawn(move || {
            if let Some(f) = dir.as_deref().filter(|_| !force).and_then(|d| cache::find(d, &root)) {
                let _ = tx.send(Done { root: f.root, tree: f.tree, trail: f.trail, at: f.at });
                return;
            }
            let tree = scan(&root, &p, &Opts::default());
            let at = now();
            // a cancelled scan is part of a tree: it is not kept
            if !p.cancel.load(Relaxed) { if let Some(d) = &dir { let _ = cache::store(d, &root, at, &tree); } }
            let _ = tx.send(Done { root, tree, trail: vec![], at });
        });
        if spawned.is_err() { return "Could not start the scan".into(); }
        let status = format!("Scanning {}...", path.display());
        self.scanning = Some(Scanning { path, prog, rx, mode });
        status
    }

    /// Test hook: is a scan running / is a result on show.
    /// Test hook: where scans are kept on disk (`None`: nowhere); forgets the ones held in memory.
    pub fn set_cache_dir_for_test(&mut self, dir: Option<PathBuf>) { self.cache_dir = dir; self.kept.clear(); }
    pub fn state_for_test(&self) -> (bool, bool) { (self.scanning.is_some(), self.shown.is_some()) }
    pub fn shown_for_test(&self) -> Option<(Mode, Vec<usize>, u64)> { self.shown.as_ref().map(|s| (s.mode, s.trail.clone(), node_at(&s.tree, &s.trail).size)) }
}

fn report(path: &Path, tree: &Node, trail: &[usize], at: u64) -> String {
    let n = node_at(tree, trail);
    format!("{}: {} in {} files, scanned {}", path.display(), human_size(n.size), n.files, cache::age(now().saturating_sub(at)))
}

fn node_at<'a>(tree: &'a Node, trail: &[usize]) -> &'a Node {
    let mut n = tree;
    for &i in trail { n = &n.children[i]; }
    n
}

impl Module for Filesystem {
    fn id(&self) -> &'static str { "filesystem" }
    fn name(&self) -> &'static str { "Filesystem" }
    fn hint(&self) -> &'static str { "Usage in the wheel of a folder: treemap and bubbles of where the space went" }

    fn wheel(&self, sel: &[PathBuf]) -> Vec<Group> {
        match sel {
            [p] if p.is_dir() => self.wheel_here(p),
            _ => vec![],
        }
    }

    fn wheel_here(&self, _dir: &Path) -> Vec<Group> { vec![Group { tag: USAGE, label: "Usage".into(), kids: vec!["Treemap".into(), "Bubbles".into()] }] }

    fn run(&mut self, tag: usize, kid: usize, sel: Vec<PathBuf>) -> Option<String> {
        let (USAGE, Some(p)) = (tag, sel.into_iter().next()) else { return None };
        let mode = if kid == 0 { Mode::Treemap } else { Mode::Bubbles };
        if let Some(s) = &self.scanning { s.prog.cancel.store(true, Relaxed); self.scanning = None; }
        Some(self.from_memory(&p, mode).unwrap_or_else(|| self.start(p, mode, false)))
    }

    fn poll(&mut self) -> Option<String> {
        let s = self.scanning.as_ref()?;
        match s.rx.try_recv() {
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => { self.scanning = None; Some("The scan stopped unexpectedly".into()) }
            Ok(d) => {
                let s = self.scanning.take()?;
                let tree = Arc::new(d.tree);
                let status = report(&s.path, &tree, &d.trail, d.at);
                self.kept.retain(|k| k.root != d.root);
                self.kept.push(Kept { root: d.root.clone(), tree: tree.clone(), at: d.at });
                if self.kept.len() > KEEP_SCANS { self.kept.remove(0); }
                self.shown = Some(Shown { root: d.root, tree, at: d.at, trail: d.trail, mode: s.mode, cache: None });
                Some(status)
            }
        }
    }

    fn busy(&self) -> bool { self.scanning.is_some() }
    fn has_panel(&self) -> bool { self.scanning.is_some() || self.shown.is_some() }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }

    fn panel(&mut self, ui: &mut Ui) -> Option<PathBuf> {
        if let Some(s) = &self.scanning {
            let body = ui.dialog_frame(520.0, 170.0, "Scanning");
            ui.begin_overlay();
            let t = ui.theme.clone();
            ui.label(rect(body.x, body.y, body.w, 24.0), &s.path.to_string_lossy(), t.fg);
            let line = format!("{} files, {} so far{}", s.prog.files.load(Relaxed), human_size(s.prog.bytes.load(Relaxed)), match s.prog.errors.load(Relaxed) { 0 => String::new(), n => format!(", {n} folders not readable") });
            ui.draw().text(body.x, body.y + 34.0, &line, 12.0, t.fg_dim, false);
            let cancel = ui.button(Id::new("usage-cancel"), rect(body.x, body.bottom() - 32.0, 120.0, 32.0), "Cancel (Esc)", BtnStyle::Normal);
            ui.end_overlay();
            ui.request_redraw();
            if cancel || ui.take_key(|k, _| k == Key::Escape) {
                s.prog.cancel.store(true, Relaxed);
                self.scanning = None;
            }
            ui.frame.keys.clear();
            return None;
        }
        let sh = self.shown.as_mut()?;
        let (open, close, rescan) = sh.draw(ui);
        if rescan { let (p, m) = (sh.path_of(&sh.trail), sh.mode); self.start(p, m, true); }
        if close { self.shown = None; }
        open
    }
}

impl Shown {
    /// Draw the panel. Returns the folder to open in the file manager and whether to close.
    fn draw(&mut self, ui: &mut Ui) -> (Option<PathBuf>, bool, bool) {
        let t = ui.theme.clone();
        let (dw, dh) = ((ui.size.x - 60.0).min(1500.0), ui.size.y - 60.0);
        let node_path = self.path_of(&self.trail);
        let body = ui.dialog_frame(dw, dh, &format!("Usage  {}", node_path.display()));
        ui.begin_overlay();
        let (mut open, mut close, mut rescan) = (None, false, false);
        let (head, rest) = body.cut_top(34.0);
        let (foot, area) = rest.inset_xy(0.0, 6.0).cut_bottom(22.0);

        // header: back, crumbs ... modes, open, close
        let mut x = head.x;
        let mut goto = None;
        let names: Vec<String> = std::iter::once(self.tree.name.rsplit('/').find(|s| !s.is_empty()).unwrap_or("/").to_string())
            .chain((0..self.trail.len()).map(|k| node_at(&self.tree, &self.trail[..=k]).name.clone())).collect();
        let first = names.len().saturating_sub(4);
        for (k, n) in names.iter().enumerate().skip(first) {
            let label = fm8_ui::text::ellipsize(n, 13.0, false, 110.0);
            let w = fm8_ui::text::measure(&label, ui.text_size(), false) + 28.0;
            if ui.button(Id::new("usage-crumb").with(k as u64), rect(x, head.y, w, 30.0), &label, if k + 1 == names.len() { BtnStyle::Primary } else { BtnStyle::Ghost }) { goto = Some(k); }
            x += w + 4.0;
        }
        let (mut rx, bw) = (head.right(), 92.0);
        for (label, act) in [("Close", 2), ("Open here", 1), ("Rescan", 4), ("Bubbles", 0), ("Treemap", 3)] {
            rx -= bw + 6.0;
            let style = if (act == 0 && self.mode == Mode::Bubbles) || (act == 3 && self.mode == Mode::Treemap) { BtnStyle::Primary } else { BtnStyle::Normal };
            if ui.button(Id::new("usage-btn").with(act as u64), rect(rx, head.y, bw, 30.0), label, style) {
                match act { 0 => self.mode = Mode::Bubbles, 3 => self.mode = Mode::Treemap, 1 => open = Some(node_path.clone()), 4 => rescan = true, _ => close = true }
            }
        }
        if let Some(k) = goto { self.trail.truncate(k); }
        if ui.key_pressed(Key::Backspace) && !self.trail.is_empty() { self.trail.pop(); }
        if ui.take_key(|k, _| k == Key::Escape) { close = true; }

        // the picture
        ui.draw().rounded(area, t.bg, 6.0);
        let tiles = self.layout(area);
        let cur = node_at(&self.tree, &self.trail);
        let mouse = ui.mouse;
        let mut hover: Option<usize> = None;
        for (i, tl) in tiles.iter().enumerate() {
            let hit = if tl.round { let c = mid(&tl.r); ui.hovered(rect(tl.r.x, tl.r.y, tl.r.w, tl.r.h)) && ((mouse.x - c.0).powi(2) + (mouse.y - c.1).powi(2)).sqrt() <= tl.r.w / 2.0 } else { ui.hovered(rect(tl.r.x, tl.r.y, tl.r.w, tl.r.h)) };
            if hit { hover = Some(i); }
        }
        for (i, tl) in tiles.iter().enumerate() {
            let rr = rect(tl.r.x, tl.r.y, tl.r.w, tl.r.h);
            let (name, size, base) = match tl.child {
                Some(c) => { let n = &cur.children[c]; (n.name.clone(), n.size, tile_color(n)) }
                None => (format!("{} more", cur.children.len().saturating_sub(BUBBLES - 1)), rest_size(cur), rgb(78, 82, 94)),
            };
            let col = if hover == Some(i) { base.mix(rgb(255, 255, 255), 0.18) } else { base };
            let radius = if tl.round { rr.w / 2.0 } else { 3.0 };
            let shape = if tl.round { rr } else { rr.inset(1.0) };
            ui.draw().rounded(shape, col, radius);
            let fg = if col.luminance() > 0.30 { rgb(20, 22, 28) } else { rgb(236, 239, 246) };
            let room = if tl.round { rr.w * 0.78 } else { rr.w - 10.0 };
            if (tl.round && rr.w >= 52.0) || (!tl.round && rr.w >= 54.0 && rr.h >= 30.0) {
                ui.push_clip(rr);
                let lines = if tl.round { rr.center().y - 14.0 } else { rr.y + 6.0 };
                let label = fm8_ui::text::ellipsize(&name, 12.0, true, room);
                let sz = human_size(size);
                // bubbles centre their text, tiles keep it in the corner
                let (x1, x2) = if tl.round { (rr.center().x - fm8_ui::text::measure(&label, 12.0, true) / 2.0, rr.center().x - fm8_ui::text::measure(&sz, 11.0, false) / 2.0) } else { (rr.x + 6.0, rr.x + 6.0) };
                ui.draw().text(x1, lines, &label, 12.0, fg, true);
                if tl.round || rr.h >= 46.0 { ui.draw().text(x2, lines + 16.0, &sz, 11.0, fg.with_alpha(200), false); }
                ui.pop_clip();
            }
        }
        // a click on a folder goes into it
        if let Some(h) = hover {
            if let Some(c) = tiles[h].child {
                let n = &cur.children[c];
                if n.dir && !n.children.is_empty() { ui.cursor = Cursor::Pointer; if ui.frame.release[0] { self.trail.push(c); } }
            }
        }
        // the line below
        let info = match hover.and_then(|h| tiles[h].child) {
            Some(c) => { let n = &cur.children[c]; format!("{}   {}   {:.1}% of this folder{}{}", n.name, human_size(n.size), 100.0 * n.size as f64 / cur.size.max(1) as f64, if n.dir { format!("   {} files", n.files) } else { String::new() }, if n.dir && !n.children.is_empty() { "   click to go in" } else { "" }) }
            None => format!("{}   {} in {} files   scanned {}   Backspace goes up, Esc closes", node_path.display(), human_size(cur.size), cur.files, cache::age(now().saturating_sub(self.at))),
        };
        ui.draw().text(foot.x, foot.y + 4.0, &fm8_ui::text::ellipsize(&info, 12.0, false, foot.w), 12.0, t.fg_dim, false);
        ui.end_overlay();
        ui.frame.keys.clear();
        (open, close, rescan)
    }

    fn path_of(&self, trail: &[usize]) -> PathBuf {
        let mut p = self.root.clone();
        let mut n: &Node = &self.tree;
        for &i in trail { n = &n.children[i]; p.push(&n.name); }
        p
    }

    /// The tiles of the folder on show for this area, from the cache when nothing changed.
    fn layout(&mut self, area: Rect) -> Vec<Tile> {
        let key = (self.trail.clone(), self.mode, area.w as u32, area.h as u32);
        if let Some((k, t)) = &self.cache { if *k == key { return t.clone(); } }
        let cur = node_at(&self.tree, &self.trail);
        let a = R { x: area.x + 4.0, y: area.y + 4.0, w: area.w - 8.0, h: area.h - 8.0 };
        let mut tiles = vec![];
        match self.mode {
            Mode::Treemap => {
                let sizes: Vec<u64> = cur.children.iter().map(|c| c.size).collect();
                for (i, r) in treemap::squarify(&sizes, a).into_iter().enumerate() {
                    if r.w >= MIN_TILE && r.h >= MIN_TILE { tiles.push(Tile { child: Some(i), r, round: false }); }
                }
            }
            Mode::Bubbles => {
                let n = cur.children.len();
                let shown = if n > BUBBLES { BUBBLES - 1 } else { n };
                let mut sizes: Vec<u64> = cur.children[..shown].iter().map(|c| c.size).collect();
                if n > shown { sizes.push(cur.children[shown..].iter().map(|c| c.size).sum()); }
                for (i, c) in bubbles::pack(&sizes, a).into_iter().enumerate() {
                    if c.r * 2.0 >= MIN_TILE { tiles.push(Tile { child: if i < shown { Some(i) } else { None }, r: R { x: c.x - c.r, y: c.y - c.r, w: c.r * 2.0, h: c.r * 2.0 }, round: true }); }
                }
            }
        }
        self.cache = Some((key, tiles.clone()));
        tiles
    }
}

fn mid(r: &R) -> (f32, f32) { (r.x + r.w / 2.0, r.y + r.h / 2.0) }

fn rest_size(cur: &Node) -> u64 { cur.children.iter().skip(BUBBLES - 1).map(|c| c.size).sum() }

fn tile_color(n: &Node) -> Color {
    if n.other { return rgb(78, 82, 94); }
    let (hue, sat, light) = if n.dir {
        (name_hue(&n.name), 0.42, 0.40)
    } else {
        (match classify_name(&n.name, false) {
            Class::Image => 150.0, Class::Audio => 285.0, Class::Video => 325.0, Class::Text | Class::Document => 205.0, Class::Code => 40.0,
            Class::Archive => 12.0, Class::Pdf => 0.0, Class::Model3d => 175.0, Class::Data => 250.0, Class::Font => 90.0, _ => 220.0,
        }, 0.30, 0.34)
    };
    hsl(hue, sat, light)
}

fn name_hue(s: &str) -> f32 {
    let mut h: u32 = 2166136261;
    for b in s.bytes() { h = (h ^ b as u32).wrapping_mul(16777619); }
    (h % 360) as f32
}

fn hsl(h: f32, s: f32, l: f32) -> Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let q = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    rgb(q(r), q(g), q(b))
}
