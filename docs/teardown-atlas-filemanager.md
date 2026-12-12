# Teardown: atlas-filemanager

Read 2026-12-12 from a shallow clone (`references/atlas-filemanager`, untracked, never committed). Licence is
AGPL-3.0-or-later, so this file records **behaviour and structure only**; no code was copied and none may be.
The program was not run (Windows-first, GPU, needs a build we did not make); screenshots in its `docs/images` were not viewed.

## Question

What does Atlas do that we liked (offline conversion from a radial wheel, five views, palette, Ctrl+K, session restore,
Quick Look, Drop Zone, treemap), and how is each piece shaped, so filem8 can build its own version on lazyUI-rs?

## Structure

Three crates plus extras (read from `ARCHITECTURE.md`):

| Crate | Owns | Lines Rust (measured) |
|---|---|---|
| `atlas-model` | data only: IDs, settings, app state, layout tree; no fs, no UI | 10 618 |
| `atlas-core` | fs, search, preview, **convert**, archives, cloud, cleanup (disk analysis) | 44 259 |
| `atlas-ui` | GPUI views, overlays, palette, converter wheel, drag and drop, themes | 123 270 |
| `atlas-win-space` | Windows disk-space engine | 9 932 |
| `atlas-search-service` | indexed background search | 4 159 |
| `extensions/`, `vendor/` | first-party sidecars (icons, Pandoc, Opus, cloud); patched GPUI forks | not measured |

Flow: input becomes an `Action`; `App` mutates state or starts async work; work answers through a `flume` channel
as `BgResult`; the UI never touches the fs from the render path. This is the same shape as `fm8-lz`
(`UiEvent` -> `App::handle`, worker threads, `poll`), so nothing to change in our architecture.

## Numbers

| Number | Value | How |
|---|---|---|
| Rust lines, whole tree | 193 906 | measured (`teardown-numbers`) |
| Rust lines, `atlas-ui` alone | 123 270 (64 %) | measured |
| Rust lines in `atlas-core/src/convert` / `atlas-ui/src/ui/converter` | 7578 / 4018 | measured (`cat *.rs | wc -l`, tests included) |
| test files | 14 | measured |
| commits in the clone | 1 (shallow, 2026-12-11) | measured; cadence unknown |
| releases | 0.1.0 (2026-10-11) .. 0.3.0 (2026-12-10) | read, CHANGELOG |
| open 1-2 star reviews, issue clusters | not read | not done |
| claimed: open+sort 100 000 files 48 ms; same-volume move 0.45 ms | read from README, Windows 11, NTFS only | not reproduced, not relevant to Linux |

For scale: `fm8-convert` plus the pie plus the context wheel is roughly a twentieth of that.

## Business

Free and open source, no account. Optional one-time "Founding License" lifts limits (panes, profiles, cloud
connections, **daily conversions**, batch rename). Windows Store first, Linux repos second. The changelog thanks outside contributors by name; team size is unknown. For us this is irrelevant: filem8 has no limits to sell.

## What each liked feature really is

**Offline conversion** (`atlas-core/src/convert`, `atlas-ui/src/ui/converter`)
- Pipeline: catalog -> immutable plan -> workers; engines are found off-thread. Nothing is bundled; a missing engine
  makes the option appear **with the missing tool named** (`ConversionOption.missing`), plus a list of installable
  engines that would add formats for the selection (`locked`). We have both (`options`, `locked`).
- Output never replaces the source; it lands beside it (or in a chosen folder) with a suffix. We have this.
- Backends, native first: images, data (csv/tsv/json/jsonl/toml), sheets, markdown, text, archives, subtitles
  (srt/vtt/ass/lrc/smi/ttml), PCM and FLAC audio, SVG/SVGZ, vCard contacts, ebooks, Office packages (zip+XML), PDF pages.
  External: ImageMagick, ffmpeg, Opus, Pandoc, Office suite, 7-Zip, Calibre, a PDF-text/OCR tool.
- **Two sides of the same ring**: *Convert* and *Actions*. Actions are same-format jobs: resize (edge px from
  settings), rotate left/right, strip metadata, compress (jpg/png), compress PDF (only with Ghostscript).
  Extensions can add ring sectors. A switch flips the sides; the user's choice is kept across rescans.
- The wheel's paint and hit test share one polar geometry ("no invisible box targets"): our `pie` does the same.

**Views** (`atlas-ui/src/ui/views`): five per pane and remembered per tab: Grid, List, Details, Miller, Tree.
- Miller: columns about 250 px wide, row 26 px; column header = folder name + item count + load state
  (loading / error / empty); each row has a checkbox slot (shown on hover or while multi-selecting), icon, truncated
  name, a caret on folders. Click on a folder selects it and opens the next column; click on a file selects it for the
  preview; double click enters or opens. Drag onto a visible folder row drops into it.
- Tree: chevron toggles expand; 1 px indent guides per depth; click, shift-click range, ctrl-click toggle;
  metadata columns (size 70 px, date 130 px) drop **right to left** when the row is narrower than 300 px, the name wins.

**Palette and Ctrl+K**: one declarative palette engine. A `PaletteSpec` is sections of items (icon, description,
shortcut badge, per-item buttons); goto bar, command palette and extension palette are all specs on one renderer and
one key model: up/down, enter, esc, **Tab toggles the description lines**, a click on a section header collapses it.
Goto shows a folder-scope pill when drilled into a folder and a "content" pill. Results stay on screen while the next
set is computed (no flicker). Every action is searchable and remappable in settings.

**Session restore**: pane/tab/split layout is a framework-neutral tree (`Linear{children,dir,shares}`), saved to
`session.json` when the window closes (setting `autosave_session`) and by a one-minute checkpoint. Closed tabs go to a
LIFO queue capped at **32**, Ctrl+Shift+T reopens the newest.

**Quick Look**: Space previews images, PDF, Office, media, code; the key is remappable; a preview button sits beside the
address bar so the pane does not depend on knowing the key.

**Drop Zone**: a list in the sidebar of *staged* paths (`StagedDrop`), with its own selection and pending tags. You park
files there, navigate elsewhere, then drag them out. It is a clipboard that survives navigation and shows up.

**Disk space** (`atlas-core/src/cleanup`): one scan builds an **immutable size tree**; moving to any folder is a lookup,
never another disk read. Files under a threshold are folded into the parent's `loose` bytes so a multi-million-file
volume keeps only directories and meaningful files. Deleting updates every ancestor total. OS folders are never offered;
deletion goes to the trash. No external cleaner or shell script runs. (The treemap drawing itself was not read.)

**Small behaviours worth keeping** (CHANGELOG): opening a folder does not select its first entry; going up or back
selects the folder you came from; sort commands in the palette, same command twice flips direction.

## Steal

1. **Actions ring** beside Convert (done 2026-12-12, `fm8_convert::Action`, sub-wheel "Actions"; compress-PDF left out): resize, rotate, strip metadata, compress, compress PDF, outputs beside the source with a suffix. Cheap with ImageMagick plus our own PNG route.
2. **Wider native routes**: json/jsonl/toml/csv, vCard, svg -> png, PDF -> page images, lrc/ttml/smi, zip as a "package" target. (Our catalog has none of json/vcf/svg.)
3. **Sizes and shapes of the views**: Miller column 250 px / row 26 px with count and load state in the header; tree right-to-left column dropping; per-tab view memory.
4. **One palette engine** with a spec (sections, icon, description, badge) shared by command palette and Ctrl+K, Tab for descriptions, collapsible sections, no flicker while results refresh.
5. **Session** as a tree of panes saved on close and by timer; closed-tab queue of 32.
6. **Drop Zone** as a persistent staged list.
7. **Size tree** that is built once and navigated by lookup; fold small files into `loose`.

## Avoid

- 124 k lines of UI in one crate and patched vendored UI-framework forks; we keep widgets in lazyUI-rs.
- Windows-backed codecs as engines (`SystemAudio`, `SystemVideo`, "Windows OCR"); on Linux we use ffmpeg and tesseract-like tools only if installed.
- Limits and licence keys on conversions (a business choice that does not apply to us).
- Claims with no Linux numbers; we measure our own before saying "faster".
- Anything copied: the AGPL would make filem8 AGPL.

## Gap (what Atlas does not do that we can)

- An "open with" sub-wheel from the system's handlers for the file type (not seen in Atlas; not searched for either).
- Atlas opens conversion from its own overlay (Ctrl+Alt+C, selection-based); ours also sits on the right-click wheel, and settings are a wheel too (both done).
- No keyboard-first path to convert (type the target format); ours could take `convert png` in the palette.

## Verdict

Atlas is a Windows-first, 190 k-line app whose feature list is ordinary; what makes it feel good is that **one
mechanism per idea** (one palette engine, one polar geometry, one catalog -> plan -> worker pipeline). We already have
the wheel and the pipeline. Build in this order, each a separate commit with tests: (1) Actions ring and the missing
native routes, (2) Details/Miller/Tree views, (3) palette engine with Ctrl+K and command search, (4) session +
closed tabs, (5) Quick Look + Drop Zone, (6) size tree and treemap.

Cheapest experiment that would prove this wrong: build step (1) only and use filem8 for a week; if the wheel's Actions
side is never touched, the "two sides" idea does not earn its place and steps 2-6 should be re-ranked by what you
actually reached for.
