# fm8-convert

Offline format conversion for filem8. Nothing is uploaded; the source is never touched; an existing file is never
replaced (`a.png`, then `a (1).png`).

    options(paths, &tools)   targets every selected file can reach, most common first
    locked(paths, &tools)    tools that are missing but would add targets (for an install hint)
    plan(src, target, &tools, &settings) -> Plan     fixes the output name and the command
    run(&plan) -> output path
    pack_options(paths, &tools)    archive formats this machine can make for a selection
    plan_pack(paths, fmt, &tools, &settings) -> Plan   one archive of the whole selection (`src/pack.rs`)

A route whose tool is not found is hidden, not offered broken. `Tools::detect()` looks on PATH.

| from -> to | route | checked against |
|---|---|---|
| any decodable image -> png | own (fm8-codec), optional longest edge | real run |
| other image targets | ImageMagick | real run |
| audio, video | ffmpeg | real run |
| csv, tsv, json, jsonl, vcf, any to any other | own (`src/data.rs` for tables, `src/json.rs`, `src/vcard.rs`). json must be an array of objects; keys become the header, a nested value is kept as JSON text, a plain number cell becomes a JSON number (`007` stays text). A contact list needs a `name` column | real run |
| srt, vtt, ass, lrc in any direction | own, UTF-8 only, ass styling dropped; lrc has one time per line, so the end of a cue is the next start (or an empty timed line), 3 s for the last | real run |
| zip, 7z, tar, tar.gz (from also rar, iso, tgz, tar.xz, tar.bz2) | `7z` and `tar`: unpack to a hidden folder beside the result, pack, remove it | real run |
| docx, odt, rtf, txt, md, html, epub | pandoc (`-f`/`-t` given explicitly); binary office formats prefer LibreOffice | fake program, docs read |
| MS Office both ways (doc, docx, xls, xlsx, ppt, pptx) and OpenDocument; documents -> pdf; csv <-> sheets | LibreOffice `--convert-to` into a scratch folder | fake program only |
| same-format picture jobs `Action`: resize (longest edge, shrink only), rotate left/right, strip metadata, compress; `NAME (resized).ext` beside the source | ImageMagick | real run, tested |
| packing the selection into one archive: zip, 7z, tar, tar.gz, tar.xz, tar.bz2, tar.zst, jar (a zip), rar. Named after the file, or the folder for several; `NAME (1).ext` when taken; names stored relative; a failed run removes its half-written file | 7z and tar run for real (zip, 7z, tar and its four compressed forms, jar); `rar` (WinRAR's program, not installed here) only against a fake script |
| epub, mobi, azw3, fb2 and word documents <-> ebooks | Calibre `ebook-convert` (epub also pandoc) | fake program only |

"Fake program" means a shell script standing in for the tool: it proves the plumbing (names, scratch folder, moving the
result, never overwriting), not that the real tool accepts the flags. Pandoc's flags were read from its manual;
LibreOffice's and Calibre's were not run. Missing: tsv from a sheet, pdf as a source (pages as pictures needs one file per page), toml, vcard quoted-printable values, text in a legacy code page. svg to a picture goes through ImageMagick (its svg reader), not tried here.

Unpacking happens beside the result, so an archive needs that much free space. Tests run the real tools and print
`SKIPPED` when one is missing: `cargo test -p fm8-convert`.
