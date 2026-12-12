# fm8-ui

The pixel toolkit behind the filem8 window: immediate-mode widgets, a backend-neutral display list (`draw.rs`,
`Cmd`), a CPU rasteriser (`soft.rs`) that is also what the tests look at, fonts (`text.rs`), icons, theme.

| file | what |
|---|---|
| `ui.rs` | `Ui`: input, layers, widgets, the popup list menu `Ui::menu` |
| `ui/pie.rs` | `Ui::pie`: the radial menu. 8 items on the inner ring, 16 on the next; an item with `kids` brings out a sub-wheel on the ring beyond the item rings. Mouse: hover lights, click picks, hub or outside closes. Keys: arrows/Tab turn, Enter/Space pick, Esc steps back. Same polar mapping for painting and hit test. |
| `draw.rs` | `Cmd` list; `Cmd::Sector` is a ring segment (angle clockwise from the top, `r0 = 0` is a disc) |
| `soft.rs` | rasteriser; sectors are anti-aliased from the signed distance to the nearest edge |

Tests: `cargo test -p fm8-ui` (`tests/pie.rs` drives the wheel with events and reads pixels back; `tests/golden` holds
the widget screenshots).
