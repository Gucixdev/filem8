# filem8

A small, fast GUI file manager in Rust with its **own widget toolkit** (no GTK/Qt/egui).
Goal: Thunar's minimalism with Dolphin-class features and better UX: tabs, split panes, bookmarks,
previews for images/audio/3D/game assets, keyboard first.

    ./run              # builds release (nice -n 19) and opens the window (fm8-ui: pixels, icons, thumbnails)
    FM8_LZ=1 ./run     # fm8-lz instead: lazyUI character grid, pie menus, Details/Tree/Miller views
    FM8_FULL=1 ./run   # also audio playback, AVIF/WebP/progressive JPEG via extra crates
    ./run --get-icons  # asks, then downloads the Papirus icon theme (GPL-3) to ~/.local/share/icons

The workspace builds only with [lazyUI-rs](https://github.com/Gucixdev/lazyUI-rs) cloned next to this folder
(`crates/fm8-lz` uses it by path):

    git clone https://github.com/Gucixdev/lazyUI-rs ../lazyUI-rs

Knobs (env): `FM8_BACKEND=vulkan|gl|soft` (default: vulkan then GL, then automatic CPU surface), `FM8_SCALE=1.5`.
Theme: `~/.config/filem8/theme` (colorado `.theme` format, reloaded live when the file changes; see docs/colorado-generator.md).
Headless render of the real UI: `filem8 --screenshot out.png [DIR] [WxH] [SCALE]`.

## Crates

| crate | what |
|---|---|
| `fm8-ui` | immediate-mode widgets (list menu, pie menu in `src/ui/pie.rs`), layout, theme, display list, CPU rasteriser (software fallback + golden tests); see its README |
| `fm8-convert` | offline format conversion and picture jobs (own code plus installed tools); see its README |
| `fm8-usage` | disk usage: folder scan with progress and cancel, squarified treemap and bubble layouts; see its README |
| `fm8-core` | model: async listing, sort/filter/selection, file ops + undo, own freedesktop trash, bookmarks, mounts, recents, inotify watch, fuzzy, frecency list of visited folders, icon-theme lookup, thumbnail cache naming (own MD5) |
| `fm8-codec` | own std-only decoders: PNG/JPEG(baseline)/GIF/BMP/QOI/TGA/PNM/TIFF/ICO/HDR, tar, zip, inflate |
| `fm8-preview` | preview loaders: images, text, archives, own glTF/GLB/OBJ/STL + software 3D renderer, PDF page 1 (poppler), audio waveform (`full`) |
| `filem8` | the app: window (winit), presenter (wgpu, CPU fallback), UI composition, thumbnails, icon set, async transfers |

Light build keeps resvg (SVG icons for breeze/Papirus) as its one heavy dependency; `full` adds symphonia/cpal audio and the `image` crate for AVIF/WebP/progressive JPEG.

## Modules

The core is browsing, tabs, copy/cut/paste, rename, trash, bookmarks and the viewer. Everything optional is a module
(`crates/filem8/src/modules/`): compiled in by a cargo feature, and switched on or off in Settings > Modules
(`mod.<id> = false` in the settings file) without a rebuild. A module keeps its own state and meets the app in a few
places: the groups it adds to the wheel (for a selection or for empty space), what a picked choice does, the report of a
finished background job and, if it has one, a panel it draws itself. Modules are compiled in, not loaded at run time.

| module | feature | adds |
|---|---|---|
| `conversions` | `conversions` (default) | Convert, Picture and Pack groups in the wheel (`fm8-convert`) |
| `filesystem` | `filesystem` (default) | Usage in the wheel of a folder or of empty space: scans on a worker thread, then a treemap or bubbles of the contents; click a folder to go in, Backspace back, Open here to take the tab there, Rescan to walk it again. A finished scan is kept in memory and in `~/.cache/filem8/usage` (one file per folder), so reopening it, or a folder below it, is instant and says how old the picture is (`fm8-usage`) |

`cargo build -p filem8 --no-default-features` builds the plain file manager. Planned: more in the filesystem module (mounts), torrents (needs a free MIT library first), command palette, sessions, Quick Look.

## Feature table (honest)

**done** = implemented and covered by `cargo test`; **built** = implemented, not automatically tested or not seen on real hardware.

| feature | status |
|---|---|
| own widget system, virtual list/grid, tabs, split, menu, tooltip, DPI | done |
| headless render to PNG + golden tests (`--screenshot`) | done |
| window on Wayland (winit), wgpu presents the CPU raster, softbuffer fallback | built (never run on the real dwl screen by the author's agent) |
| GPU-native draw | planned (CPU rasterise now) |
| list (resizable/toggleable columns: size, date, type, MIME, perms, owner, items), tiles, compact; per-folder memory | done |
| tiles: real thumbnails (images, PDF, 3D, video via ffmpeg, audio waveform), size 64-512px slider, checkerboard for alpha, folder collage, info line, hover animation, freedesktop disk cache | done (video/PDF need ffmpeg/pdftoppm, untested without them) |
| icons from the freedesktop theme (breeze/Papirus/Adwaita, SVG+PNG), symbolic toolbar icons tinted to the UI | done (Papirus unverified on this machine) |
| filter bar (Ctrl+F, fuzzy name), type-to-find | done (content search **planned**) |
| Ctrl+K go to a folder you have been to (fuzzy, ranked by how often and how lately; bookmarks and open tabs too), Ctrl+Shift+P command palette | done |
| rename, copy/cut/paste, drag and drop, new folder, trash, undo | done |
| async copy/move with progress panel and cancel | done |
| preview pane in the window (F3), dual pane with per-pane tabs, F5 copy / F6 move | done |
| bookmarks (add/rename/reorder/remove/drop; GTK compatible), XDG dirs, mounts (one per device), recents | done |
| settings panel (Ctrl+,) persisted, live apply; editable key bindings | done |
| breadcrumbs (full path) + editable path bar with completion | done |
| right-click pie menu (`Ui::pie`, sectors drawn by `Cmd::Sector`): one ring: Open, Copy, Cut, Rename, Trash, View and the sub-wheels Convert (formats from `fm8-convert`), Picture (resize, rotate, strip, compress), Pack (zip, 7z, tar and its compressed forms, jar, rar) and More (new tab, bookmark, other pane); a missing program hides its routes; jobs run on a worker thread and land beside the source | done in headless tests, never seen on the real screen |
| audio playback | built |

## Keys

Arrows/PgUp/PgDn/Home/End move; Enter open; Backspace back (or up); Alt+Left/Right/Up history/parent;
Ctrl+L path; Ctrl+K go to folder; Ctrl+Shift+P commands; Ctrl+F filter; Ctrl+T/W tabs, Ctrl+Shift+T reopens the last closed one (the tabs of the last session come back on start, switch in Settings); Ctrl+Tab next tab; Ctrl+H hidden; Ctrl+A all; Ctrl+C/X/V; Del trash; Ctrl+Z undo;
Ctrl+1/2/3 list/tiles/compact; F2 rename; F3 layout (single/dual/preview); F5/F6 copy/move to the other pane; Ctrl+D bookmark; Ctrl+, settings; Ctrl+Q quit.

![filem8 tiles](docs/screenshot.png)

## Design notes

* Immediate mode: the UI is a pure function of state; persistent bits (scroll, split ratio, caret, focus) live in `Ui` keyed by hashed ids.
* Everything the widgets draw is a backend-neutral display list; `soft` rasterises it on the CPU, so tests need no GPU and `FM8_BACKEND=soft` works everywhere.
* Minimal dependencies: trash, config parser, image/tar/zip decoders, inotify, MIME sniffing, MD5, glTF are own std-only modules. Honest limits: no progressive JPEG/WebP/AVIF without `full`; TIFF without tiles/planar/CMYK; no EXIF orientation.
* Tests never touch real files: temp dirs, trash tests set `XDG_DATA_HOME`, thumbnail tests `XDG_CACHE_HOME`.


# filem8  viewer 
podglad plikow metadane view czy nawet sciezka muzyczna spektogram czy nie pamietam jak to sie nazywa XD 
tylko podglad bez edycji 
image 3d 2d sound video texture etc excel onlyoffice libreoffice msoffice 
jpg png webp animp avif mp3 mp4 pdf doc docx 
latwo rozszerzalne o nowe formaty 
przelaczanie sie czy pokaz slajdow rowniez 


# filem8 
+ time diff viewer 
+ torrents klient
+ 7zip/winrar like client 
+ virtual disks 
+ symlinks 
+ compression extraction 
+ wyswietlanie skrotow klawiszowych i filem8 i viewer 
+ podglad rar tar etc normalnie jak 7zip czy 
+ ogl featuresy od 8zip qbittorrent 
+ tagowanie i grupowanie 
+ pdf viewer 
+ file converter 


filem8 ma byc minimalistyczny w miare mozliwosci nie przeciazac uzytkownikow opcjami ale tez nie blokowac i rzecczy takie jak 
dolphin thunar manfm 7zip winrar qbittorrent filezilla 
torr - do szukania plikow w sieci tor XD taki bylo tez narzedzie gdzies 
poprostu w jednym rustowym programie z dobrze dobranym UI/UX 
dostosowany do tworcow contentu artystow etc czy nawet muzykow 


 

dla jpg png webp standardowych formatow cnie modeli 3d fbx etc i textur chcialbym w miniaturkach plikow widziec zawsze podglad bez ikonek XD 
pliki textowe moga miec ikonke z .extension narysowana XD i tyle czyli pusty plik i np .exe w srodku znaczek albo .json w ten sposob 



















 


