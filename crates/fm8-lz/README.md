# fm8-lz

filem8's folder view on lazyUI-rs, in a native Wayland window: `cargo run -p fm8-lz -- [DIR]`. It follows finedesktop's
theme when that runs. fm8-ui stays until this has the same features.

| Key | Does |
|---|---|
| space, ctrl-a, ctrl-click | mark rows in the list (`*`); delete, ctrl-c and ctrl-x then act on all of them |
| ctrl-p | preview pane: text, archive listing, picture, folder size, metadata of the entry under the cursor (loaded off the UI thread by `fm8-preview`) |
| alt-t, ctrl-r | trash view: the list shows what was trashed (newest first); ctrl-r restores the marked rows, delete removes them for good after a question, alt-t leaves |
| ctrl-, | settings view: a wheel with one sector per preference (hidden files, sort key, order, confirm before trash), its choices on the ring outside, the current one starred; a pick changes the folder at once and writes `~/.config/filem8/settings` (the file `filem8` uses); esc leaves |
| right click, shift-f10 | the context wheel (a `pie` of lazyUI-rs): Open, Copy, Cut, Paste, Rename, Trash, Properties and Convert on the inner ring. Convert has a sub-wheel with every format `fm8-convert` can make from the selection, run on its own thread, the result lands beside the original and never replaces a file; with no program for it the sector says which one is missing. On pictures (png, jpg, webp, bmp, tiff) an Actions sector adds resize, rotate left/right, strip metadata and compress, saved as `NAME (rotated).ext` beside the original. Over empty space: Paste, New folder and View |
| alt-1 … alt-4, wheel over empty space → View | the folder as List, Details (size, date, permissions), Tree (enter opens a folder in place, links are never opened) or Miller (parent folders in a column on the left, the folder under the cursor listed in the preview pane). The choice is kept as `lz_view` in the settings file; the logic is in `src/views.rs` |
| ctrl-t, ctrl-w, ctrl-tab, ctrl-shift-tab | new tab (same folder), close tab, next tab, previous tab; the tab bar shows with two or more tabs and a click switches; each tab keeps its folder and cursor row |
| f9, ctrl-d | places sidebar (Home, XDG folders, Trash, bookmarks, mounted disks with free space); ctrl-d bookmarks the folder shown in `~/.config/gtk-3.0/bookmarks`, the file `filem8` uses |
| enter | open the folder, or go to the path typed in the bar |
| alt-up | parent folder, cursor on the one just left |
| ctrl-l | focus the path bar |
| ctrl-g | switch between the list and the thumbnail grid |
| ctrl-i | properties window (floats, drag the title, esc closes) |
| delete | ask, then move the entry to the trash |
| f2 | rename the entry (a name box) |
| ctrl-n | new folder (a name box) |
| ctrl-c, ctrl-x, ctrl-v | copy or cut the entry, paste it into the folder shown (on its own thread, a taken name gets a copy name; a paste that takes longer shows a progress bar) |
| esc | stop the running paste (a stopped copy leaves nothing behind; a stopped move keeps what already arrived and can be undone) |
| ctrl-z | undo the last change (trash, rename, new folder, paste) |

Thumbnails and theme icons are made on a worker thread (`src/thumbs.rs`): pictures are decoded with fm8-codec and shrunk to
128 px, other entries get an icon from the first usable PNG icon theme (AdwaitaLegacy and Adwaita are tried by name when the
index hides them). SVG-only themes are not read yet.

`cargo run -p fm8-lz --example shot -- DIR OUT` writes `OUT-list.png`, `OUT-grid.png` and `OUT-props.png` without a
compositor, drawn by the same rasteriser as the window. Tests: `cargo test -p fm8-lz`.
