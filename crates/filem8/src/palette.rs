//! Ctrl+K jumps to a folder, Ctrl+Shift+P runs a command: one centred box, type to narrow, Up/Down to choose,
//! Enter to go, Esc to close. Folders come from where you have been (frecency) plus bookmarks and open tabs;
//! nothing here touches the disk until a folder is picked.
use crate::app::App;
use fm8_core::settings::ViewMode;
use fm8_ui::*;
use std::path::PathBuf;

const ROWS: usize = 9;
const ROW_H: f32 = 30.0;

/// Every command the palette offers: id, label. The id is what `run_command` matches on.
pub const COMMANDS: &[(&str, &str)] = &[
    ("new_tab", "New tab"), ("close_tab", "Close tab"), ("reopen_tab", "Reopen closed tab"),
    ("up", "Go to parent folder"), ("back", "Go back"), ("forward", "Go forward"), ("path", "Edit the path"),
    ("reload", "Reload"), ("hidden", "Show or hide hidden files"), ("filter", "Filter files"),
    ("list", "View: detailed list"), ("grid", "View: icons and thumbnails"), ("compact", "View: compact"),
    ("layout", "Next layout (single, dual, preview)"), ("new_folder", "New folder"), ("select_all", "Select all"),
    ("undo", "Undo"), ("bookmark", "Bookmark or unbookmark this folder"), ("trash", "Open the trash"), ("settings", "Settings"),
];

pub enum Entry { Folder(PathBuf), Command(&'static str, &'static str) }

pub struct Palette { pub commands: bool, pub query: String, pub sel: usize }

/// Commands whose label fits `q` (fuzzy), best first; all of them, in table order, for an empty query.
pub fn match_commands(q: &str) -> Vec<(&'static str, &'static str)> {
    let q = q.trim().to_lowercase();
    let mut v: Vec<(i32, usize, &'static str, &'static str)> = COMMANDS.iter().enumerate()
        .filter_map(|(i, (id, label))| fm8_core::fuzzy::score(&q, &label.to_lowercase()).map(|s| (s, i, *id, *label))).collect();
    if !q.is_empty() { v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1))); }
    v.into_iter().map(|(_, _, id, l)| (id, l)).collect()
}

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

impl App {
    pub fn open_palette(&mut self, commands: bool) { self.palette = Some(Palette { commands, query: String::new(), sel: 0 }); }

    pub(crate) fn entries(&self, p: &Palette) -> Vec<Entry> {
        if p.commands { return match_commands(&p.query).into_iter().map(|(i, l)| Entry::Command(i, l)).collect(); }
        let mut extra: Vec<PathBuf> = self.bookmarks.iter().map(|b| b.path.clone()).collect();
        extra.extend(self.tabs.iter().map(|t| t.model.dir.clone()));
        let here = &self.tabs[self.active].model.dir;
        self.frecent.ranked(&p.query, &extra, now(), ROWS * 4).into_iter().filter(|d| d != here).map(Entry::Folder).collect()
    }

    /// What the folder box lists right now, as paths (for tests and the like).
    pub fn palette_folders(&self) -> Vec<String> {
        let Some(p) = &self.palette else { return vec![] };
        self.entries(p).into_iter().filter_map(|e| match e { Entry::Folder(d) => Some(d.to_string_lossy().into_owned()), _ => None }).collect()
    }

    /// Remember a visited folder (the file is written by `tick`).
    pub(crate) fn note_visit(&mut self, dir: &std::path::Path) { self.frecent.visit(dir, now()); self.frecent_dirty = true; }

    pub(crate) fn save_frecent(&mut self) {
        if !std::mem::take(&mut self.frecent_dirty) { return; }
        if let Some(d) = &self.cfg_dir { let _ = self.frecent.save(&d.join("visited.tsv")); }
    }

    pub(crate) fn palette_dialog(&mut self, ui: &mut Ui) {
        let Some(mut p) = self.palette.take() else { return };
        let t = ui.theme.clone();
        let body = ui.dialog_frame(600.0, 96.0 + ROWS as f32 * ROW_H, if p.commands { "Run a command" } else { "Go to folder" });
        let id = Id::new("palette-input");
        if ui.focus != Some(id) { ui.focus = Some(id); }
        let n = self.entries(&p).len();
        if ui.take_key(|k, _| k == Key::Down) && n > 0 { p.sel = (p.sel + 1) % n; }
        if ui.take_key(|k, _| k == Key::Up) && n > 0 { p.sel = (p.sel + n - 1) % n; }
        let (input, list) = body.cut_top(36.0);
        let before = p.query.clone();
        ui.begin_overlay();
        let resp = ui.text_input(id, input, &mut p.query, if p.commands { "Type a command" } else { "Type part of a folder name or path" });
        ui.end_overlay();
        if p.query != before { p.sel = 0; }
        let entries = self.entries(&p);
        let sel = p.sel.min(entries.len().saturating_sub(1));
        let first = sel.saturating_sub(ROWS - 1);
        let list = list.inset_xy(0.0, 8.0);
        let mut picked = None;
        ui.begin_overlay();
        for (row, (i, e)) in entries.iter().enumerate().skip(first).take(ROWS).enumerate().map(|(r, x)| (r, x)) {
            let r = rect(list.x, list.y + row as f32 * ROW_H, list.w, ROW_H);
            let hot = ui.hovered(r);
            if i == sel { ui.draw().rounded(r, t.accent, 6.0); } else if hot { ui.draw().rounded(r, t.bg, 6.0); }
            let fg = if i == sel { t.accent_fg } else { t.fg };
            match e {
                Entry::Folder(d) => {
                    let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
                    let nw = fm8_ui::text::measure(&name, t.font_size, true) + 20.0;
                    ui.label_ex(rect(r.x + 10.0, r.y, nw, r.h), &name, fg, true, 0.0);
                    let dim = if i == sel { t.accent_fg } else { t.fg_dim };
                    ui.label(rect(r.x + 10.0 + nw, r.y, (r.w - nw - 20.0).max(0.0), r.h), &d.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), dim);
                    if hot && ui.frame.press[0] { picked = Some(i); }
                }
                Entry::Command(_, label) => {
                    ui.label(rect(r.x + 10.0, r.y, r.w - 20.0, r.h), label, fg);
                    if hot && ui.frame.press[0] { picked = Some(i); }
                }
            }
        }
        if entries.is_empty() { ui.label(rect(list.x + 10.0, list.y, list.w - 20.0, ROW_H), if p.commands { "No such command" } else { "Nowhere you have been matches. Ctrl+L types a path." }, t.fg_dim); }
        ui.end_overlay();
        if resp.submitted && !entries.is_empty() { picked = Some(sel); }
        if resp.cancelled { ui.focus = None; return; }
        match picked.and_then(|i| entries.into_iter().nth(i)) {
            Some(Entry::Folder(d)) => { ui.focus = None; self.goto(d, true); }
            Some(Entry::Command(c, _)) => { ui.focus = None; self.run_command(ui, c); }
            None => { p.sel = sel; self.palette = Some(p); }
        }
    }

    fn run_command(&mut self, ui: &mut Ui, id: &str) {
        let dir = self.tabs[self.active].model.dir.clone();
        match id {
            "new_tab" => self.new_tab(dir),
            "close_tab" => self.close_tab(self.active),
            "reopen_tab" => self.reopen_tab(),
            "up" => self.go_up(),
            "back" => self.go_back(),
            "forward" => self.go_fwd(),
            "path" => { self.path_edit = Some(dir.to_string_lossy().into_owned()); ui.focus = Some(Id::new("pathedit")); }
            "reload" => self.tabs[self.active].model.reload(),
            "hidden" => { let m = &mut self.tabs[self.active].model; m.show_hidden = !m.show_hidden; m.rebuild_view(); self.remember(); }
            "filter" => self.toggle_search(ui),
            "list" => self.set_mode(ViewMode::List),
            "grid" => self.set_mode(ViewMode::Grid),
            "compact" => self.set_mode(ViewMode::Compact),
            "layout" => self.cycle_layout(),
            "new_folder" => self.new_folder_here(),
            "select_all" => self.tabs[self.active].model.select_all(),
            "undo" => self.undo(),
            "bookmark" => self.toggle_bookmark(&dir),
            "trash" => self.open_trash(),
            "settings" => self.open_settings(),
            _ => {}
        }
    }
}
