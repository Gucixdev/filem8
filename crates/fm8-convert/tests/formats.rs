use fm8_convert::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fm8-convert-f").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn tf(ext: &str) -> &'static Format { format(ext).unwrap() }

fn convert(src: &Path, ext: &str, tools: &Tools) -> Result<PathBuf, String> {
    run(&plan(src, tf(ext), tools, &Settings::default())?)
}

fn have(t: Tool) -> bool {
    let ok = Tools::detect().has(t);
    if !ok { eprintln!("SKIPPED: {} not installed", t.name()); }
    ok
}

fn leftovers(d: &Path) -> Vec<String> {
    std::fs::read_dir(d).unwrap().filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(".fm8-")).collect()
}

// ---- names -------------------------------------------------------------------------------

#[test]
fn compound_extensions() {
    assert_eq!(split_name(Path::new("/x/a.tar.gz")), ("a".into(), "tar.gz".into()));
    assert_eq!(split_name(Path::new("/x/My.Backup.TAR.GZ")), ("My.Backup".into(), "tar.gz".into()));
    assert_eq!(split_name(Path::new("/x/a.b.zip")), ("a.b".into(), "zip".into()));
    assert_eq!(split_name(Path::new("/x/noext")), ("noext".into(), "".into()));
}

// ---- subtitles (own) ---------------------------------------------------------------------

const SRT: &str = "1\n00:00:01,000 --> 00:00:02,500\nHello\nworld\n\n2\n00:01:00,5 --> 01:00:00,000\nBye\n\n";

#[test]
fn srt_to_vtt_and_back() {
    let d = dir("srtvtt");
    let src = d.join("s.srt");
    std::fs::write(&src, SRT).unwrap();
    let vtt = convert(&src, "vtt", &Tools::none()).unwrap();
    let text = std::fs::read_to_string(&vtt).unwrap();
    assert_eq!(text, "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello\nworld\n\n00:01:00.500 --> 01:00:00.000\nBye\n\n");
    let o = d.join("o");
    std::fs::create_dir(&o).unwrap();
    let set = Settings { out_dir: Some(o), ..Settings::default() };
    let back = run(&plan(&vtt, tf("srt"), &Tools::none(), &set).unwrap()).unwrap();
    assert_eq!(std::fs::read_to_string(back).unwrap(), "1\n00:00:01,000 --> 00:00:02,500\nHello\nworld\n\n2\n00:01:00,500 --> 01:00:00,000\nBye\n\n");
}

#[test]
fn vtt_short_clock_settings_and_ids() {
    let d = dir("vtt");
    let src = d.join("s.vtt");
    std::fs::write(&src, "\u{feff}WEBVTT\r\n\r\nintro\r\n00:01.250 --> 00:03.000 align:start position:0%\r\n<i>Hi</i>\r\n\r\n").unwrap();
    let srt = convert(&src, "srt", &Tools::none()).unwrap();
    assert_eq!(std::fs::read_to_string(srt).unwrap(), "1\n00:00:01,250 --> 00:00:03,000\n<i>Hi</i>\n\n");
}

#[test]
fn ass_strips_styling_and_roundtrips_lines() {
    let d = dir("ass");
    let src = d.join("s.srt");
    std::fs::write(&src, "1\n00:00:01,000 --> 00:00:02,000\n<i>one</i>\ntwo\n\n").unwrap();
    let ass = convert(&src, "ass", &Tools::none()).unwrap();
    let text = std::fs::read_to_string(&ass).unwrap();
    assert!(text.contains("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,one\\Ntwo\n"), "{text}");
    let o = d.join("o");
    std::fs::create_dir(&o).unwrap();
    let set = Settings { out_dir: Some(o), ..Settings::default() };
    let back = run(&plan(&ass, tf("srt"), &Tools::none(), &set).unwrap()).unwrap();
    assert_eq!(std::fs::read_to_string(back).unwrap(), "1\n00:00:01,000 --> 00:00:02,000\none\ntwo\n\n");
}

#[test]
fn ass_override_tags_and_comma_in_text() {
    let d = dir("ass2");
    let src = d.join("s.ass");
    std::fs::write(&src, "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
Dialogue: 0,0:00:05.00,0:00:06.50,Default,,0,0,0,,{\\an8}Well, {\\b1}yes{\\b0}\\Nno\\hmore\n\
Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,first\n").unwrap();
    let srt = convert(&src, "srt", &Tools::none()).unwrap();
    assert_eq!(std::fs::read_to_string(srt).unwrap(),
        "1\n00:00:01,000 --> 00:00:02,000\nfirst\n\n2\n00:00:05,000 --> 00:00:06,500\nWell, yes\nno more\n\n");
}

#[test]
fn subtitles_refuse_garbage_and_legacy_codepages() {
    let d = dir("subbad");
    let a = d.join("a.srt");
    std::fs::write(&a, "nothing timed here").unwrap();
    assert!(convert(&a, "vtt", &Tools::none()).unwrap_err().contains("no subtitles"));
    let b = d.join("b.srt");
    std::fs::write(&b, b"1\n00:00:01,000 --> 00:00:02,000\nza\xbf\xf3\xb3\xe6\n\n").unwrap();
    assert!(convert(&b, "vtt", &Tools::none()).unwrap_err().contains("UTF-8"));
}

// ---- archives (real 7z and tar) ----------------------------------------------------------

fn tree(d: &Path) {
    std::fs::create_dir_all(d.join("sub")).unwrap();
    std::fs::write(d.join("a.txt"), "alpha").unwrap();
    std::fs::write(d.join("-weird name.txt"), "dash").unwrap();
    std::fs::write(d.join("sub/b.txt"), "beta").unwrap();
}

fn check_tree(d: &Path) {
    assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "alpha");
    assert_eq!(std::fs::read_to_string(d.join("-weird name.txt")).unwrap(), "dash");
    assert_eq!(std::fs::read_to_string(d.join("sub/b.txt")).unwrap(), "beta");
}

fn unpack(archive: &Path, into: &Path) {
    std::fs::create_dir_all(into).unwrap();
    let ok = if archive.to_string_lossy().contains(".tar") {
        Command::new("tar").arg("-xf").arg(archive).arg("-C").arg(into).status().unwrap().success()
    } else {
        Command::new("7z").args(["x", "-y", "-bd"]).arg(format!("-o{}", into.display())).arg("--").arg(archive)
            .output().unwrap().status.success()
    };
    assert!(ok, "could not unpack {}", archive.display());
}

#[test]
fn archive_chain_keeps_every_file() {
    if !have(Tool::SevenZip) || !have(Tool::Tar) { return; }
    let tools = Tools::detect();
    let d = dir("chain");
    let src_tree = d.join("src");
    tree(&src_tree);
    let tar = d.join("pack.tar");
    assert!(Command::new("tar").arg("-cf").arg(&tar).arg("-C").arg(&src_tree).arg("--").arg("./a.txt")
        .arg("./-weird name.txt").arg("./sub").status().unwrap().success());
    let zip = convert(&tar, "zip", &tools).unwrap();
    let sz = convert(&zip, "7z", &tools).unwrap();
    let tgz = convert(&sz, "tar.gz", &tools).unwrap();
    let tar2 = convert(&tgz, "tar", &tools).unwrap();
    assert_eq!(zip, d.join("pack.zip"));
    assert_eq!(tgz, d.join("pack.tar.gz"));
    assert_eq!(tar2, d.join("pack (1).tar"), "pack.tar exists, so the new name steps aside");
    for a in [&zip, &sz, &tgz, &tar2] { let o = d.join(format!("out-{}", a.file_name().unwrap().to_string_lossy())); unpack(a, &o); check_tree(&o); }
    assert!(leftovers(&d).is_empty(), "{:?}", leftovers(&d));
    assert!(tar.exists());
}

#[test]
fn tar_gz_name_does_not_leave_tar_in_the_stem() {
    if !have(Tool::SevenZip) || !have(Tool::Tar) { return; }
    let tools = Tools::detect();
    let d = dir("stem");
    tree(&d.join("src"));
    let tgz = d.join("x.tar.gz");
    assert!(Command::new("tar").arg("-czf").arg(&tgz).arg("-C").arg(d.join("src")).arg("./a.txt").status().unwrap().success());
    assert_eq!(convert(&tgz, "zip", &tools).unwrap(), d.join("x.zip"));
}

#[test]
fn empty_or_broken_archive_is_an_error_and_cleans_up() {
    if !have(Tool::SevenZip) || !have(Tool::Tar) { return; }
    let tools = Tools::detect();
    let d = dir("emptyarc");
    let e = d.join("e.tar");
    assert!(Command::new("tar").arg("-cf").arg(&e).arg("-T").arg("/dev/null").status().unwrap().success());
    assert!(convert(&e, "zip", &tools).unwrap_err().contains("empty"));
    let b = d.join("bad.zip");
    std::fs::write(&b, b"not an archive at all").unwrap();
    assert!(convert(&b, "7z", &tools).is_err());
    assert!(leftovers(&d).is_empty(), "{:?}", leftovers(&d));
    assert!(!d.join("e.zip").exists() && !d.join("bad.7z").exists() || std::fs::metadata(d.join("bad.7z")).map(|m| m.len() == 0).unwrap_or(true));
}

// ---- pandoc, LibreOffice, Calibre: fake programs, so this proves the plumbing, not their flags

fn fake_bin(name: &str, only: &[&str]) -> (PathBuf, Tools) {
    let bin = dir(name).join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let write = |n: &str, body: &str| {
        use std::os::unix::fs::PermissionsExt;
        if !only.contains(&n) { return; }
        let p = bin.join(n);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    // pandoc: write its own arguments into the file given with -o
    write("pandoc", "args=\"$*\"; while [ $# -gt 0 ]; do [ \"$1\" = -o ] && out=\"$2\"; shift; done; echo \"$args\" > \"$out\"");
    // soffice: write <outdir>/<source stem>.<convert-to without :filter>, and record the profile argument
    write("soffice", "prof=; while [ $# -gt 0 ]; do case \"$1\" in --outdir) o=\"$2\"; shift;; --convert-to) e=\"${2%%:*}\"; f=\"$2\"; shift;; -env:*) prof=\"$1\";; *) s=\"$1\";; esac; shift; done; b=$(basename \"$s\"); echo \"$f $prof\" > \"$o/${b%.*}.$e\"");
    write("ebook-convert", "echo converted > \"$2\"");
    (bin.clone(), Tools::from_dirs(&[bin]))
}

#[test]
fn pandoc_gets_explicit_formats() {
    let (bin, tools) = fake_bin("pandoc", &["pandoc"]);
    let d = bin.parent().unwrap().to_path_buf();
    let src = d.join("n.docx");
    std::fs::write(&src, b"x").unwrap();
    for (to, want) in [("md", "-f docx -t markdown -o"), ("txt", "-f docx -t plain -o"), ("html", "-f docx -t html -s -o"), ("epub", "-f docx -t epub -o")] {
        let p = plan(&src, tf(to), &tools, &Settings::default()).unwrap();
        let got = std::fs::read_to_string(run(&p).unwrap()).unwrap();
        assert!(got.contains(want), "{to}: {got}");
        assert!(got.trim_end().ends_with("n.docx"), "{to}: {got}");
    }
}

#[test]
fn libreoffice_output_is_moved_next_to_the_source_and_the_scratch_folder_goes() {
    let (bin, tools) = fake_bin("office", &["soffice", "pandoc"]);
    let d = bin.parent().unwrap().to_path_buf();
    let src = d.join("report.docx");
    std::fs::write(&src, b"x").unwrap();
    let pdf = convert(&src, "pdf", &tools).unwrap();
    assert_eq!(pdf, d.join("report.pdf"));
    let got = std::fs::read_to_string(&pdf).unwrap();
    assert!(got.starts_with("pdf -env:UserInstallation=file://"), "{got}");
    let old = convert(&src, "doc", &tools).unwrap();
    assert!(std::fs::read_to_string(old).unwrap().starts_with("doc "));
    let txt = convert(&src, "txt", &tools).unwrap();
    assert!(std::fs::read_to_string(txt).unwrap().starts_with("txt:Text "));
    let again = convert(&src, "pdf", &tools).unwrap();
    assert_eq!(again, d.join("report (1).pdf"));
    assert!(leftovers(&d).is_empty(), "{:?}", leftovers(&d));
}

#[test]
fn sheets_slides_and_csv_go_through_libreoffice() {
    let (bin, tools) = fake_bin("sheets", &["soffice"]);
    let d = bin.parent().unwrap().to_path_buf();
    for (name, to) in [("t.xlsx", "csv"), ("t.xlsx", "pdf"), ("t.ods", "xlsx"), ("s.pptx", "pdf"), ("s.odp", "pptx"), ("t.csv", "xlsx"), ("t.xlsx", "xls"), ("s.pptx", "ppt"), ("t.xls", "xlsx")] {
        let src = d.join(name);
        std::fs::write(&src, b"x").unwrap();
        let out = convert(&src, to, &tools).unwrap();
        assert!(std::fs::read_to_string(out).unwrap().starts_with(to), "{name} -> {to}");
    }
    // no tsv from a sheet: the filter needs a separator option
    assert!(plan(&d.join("t.xlsx"), tf("tsv"), &tools, &Settings::default()).is_err());
}

#[test]
fn ebooks_go_through_calibre() {
    let (bin, tools) = fake_bin("books", &["ebook-convert", "pandoc"]);
    let d = bin.parent().unwrap().to_path_buf();
    let src = d.join("b.epub");
    std::fs::write(&src, b"x").unwrap();
    for to in ["mobi", "azw3", "fb2", "txt", "docx"] {
        let out = convert(&src, to, &tools).unwrap();
        assert_eq!(std::fs::read_to_string(out).unwrap(), "converted\n", "{to}");
    }
    // a word document becomes mobi through Calibre; epub through pandoc
    let doc = d.join("c.docx");
    std::fs::write(&doc, b"x").unwrap();
    assert_eq!(std::fs::read_to_string(convert(&doc, "mobi", &tools).unwrap()).unwrap(), "converted\n");
    assert!(std::fs::read_to_string(convert(&doc, "epub", &tools).unwrap()).unwrap().contains("-t epub"));
}

// ---- what is offered ---------------------------------------------------------------------

fn exts(paths: &[&str], tools: &Tools) -> Vec<&'static str> {
    let p: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    options(&p, tools).iter().map(|c| c.target.ext).collect()
}

#[test]
fn what_each_kind_can_become() {
    let all = Tools::all();
    let docx = exts(&["/x/a.docx"], &all);
    for t in ["pdf", "doc", "odt", "rtf", "txt", "md", "html", "epub", "mobi"] { assert!(docx.contains(&t), "docx -> {t}"); }
    assert!(!docx.contains(&"docx") && !docx.contains(&"png") && !docx.contains(&"xlsx"));
    let legacy = exts(&["/x/a.doc"], &all);
    assert!(legacy.contains(&"pdf") && !legacy.contains(&"md"), "legacy .doc only through LibreOffice: {legacy:?}");
    let sheet = exts(&["/x/a.xlsx"], &all);
    assert!(sheet.contains(&"csv") && sheet.contains(&"xls") && sheet.contains(&"ods") && sheet.contains(&"pdf") && !sheet.contains(&"tsv"));
    assert!(exts(&["/x/a.csv"], &all).contains(&"xlsx"));
    // the whole MS Office family both ways
    assert!(exts(&["/x/a.xls"], &all).contains(&"xlsx") && exts(&["/x/a.ppt"], &all).contains(&"pptx"));
    assert!(exts(&["/x/a.pptx"], &all).contains(&"ppt") && exts(&["/x/a.pptx"], &all).contains(&"odp"));
    assert!(!exts(&["/x/a.doc"], &all).contains(&"doc"), "same format is not offered");
    let zip = exts(&["/x/a.zip"], &all);
    assert_eq!(zip, ["7z", "tar", "tar.gz"]);
    assert_eq!(exts(&["/x/a.rar"], &all), ["zip", "7z", "tar", "tar.gz"]);
    assert_eq!(exts(&["/x/a.tgz"], &all), ["zip", "7z", "tar", "tar.gz"]);
    assert_eq!(exts(&["/x/a.mobi"], &all).iter().filter(|e| ["epub", "azw3", "fb2"].contains(e)).count(), 3);
    assert!(exts(&["/x/a.pdf"], &all).is_empty(), "pdf is only a target");
    assert!(exts(&["/x/a.docx", "/x/b.mp3"], &all).is_empty());
}

#[test]
fn subtitles_need_no_tool_and_archives_need_theirs() {
    assert_eq!(exts(&["/x/a.srt"], &Tools::none()), ["vtt", "ass", "lrc"]);
    assert_eq!(exts(&["/x/a.ass", "/x/b.vtt"], &Tools::none()), ["srt", "vtt", "ass", "lrc"]);
    assert!(exts(&["/x/a.zip"], &Tools::none()).is_empty());
    let l = locked(&[PathBuf::from("/x/a.zip")], &Tools::none());
    assert_eq!(l, [Tool::SevenZip]);
}

#[test]
fn locked_names_every_missing_engine_for_a_document() {
    let l = locked(&[PathBuf::from("/x/a.docx")], &Tools::none());
    for t in [Tool::Office, Tool::Pandoc, Tool::Calibre] { assert!(l.contains(&t), "{l:?}"); }
    // with only LibreOffice installed, pandoc and Calibre routes stay locked
    let bin = dir("onlyoffice");
    std::fs::write(bin.join("soffice"), "#!/bin/sh\n").unwrap();
    let l = locked(&[PathBuf::from("/x/a.docx")], &Tools::from_dirs(&[bin]));
    assert!(!l.contains(&Tool::Office) && l.contains(&Tool::Pandoc) && l.contains(&Tool::Calibre), "{l:?}");
}

// ---- records, contacts, lyrics ---------------------------------------------------------------

#[test]
fn csv_becomes_json_and_jsonl_beside_the_file_and_a_second_run_keeps_both() {
    let d = dir("records");
    let src = d.join("people.csv");
    std::fs::write(&src, "name,age\nAda,36\nAlan,41\n").unwrap();
    let json = convert(&src, "json", &Tools::none()).unwrap();
    assert_eq!(json, d.join("people.json"));
    assert_eq!(std::fs::read_to_string(&json).unwrap(), "[\n  {\n    \"name\": \"Ada\",\n    \"age\": 36\n  },\n  {\n    \"name\": \"Alan\",\n    \"age\": 41\n  }\n]\n");
    let lines = convert(&json, "jsonl", &Tools::none()).unwrap();
    assert_eq!(std::fs::read_to_string(&lines).unwrap(), "{\"name\":\"Ada\",\"age\":36}\n{\"name\":\"Alan\",\"age\":41}\n");
    assert_eq!(convert(&src, "json", &Tools::none()).unwrap(), d.join("people (1).json"), "an existing result is never replaced");
    let bad = d.join("bad.json");
    std::fs::write(&bad, "{\"a\": 1}").unwrap();
    let e = convert(&bad, "csv", &Tools::none()).unwrap_err();
    assert!(e.contains("array of objects"), "{e}");
    assert!(!d.join("bad.csv").exists(), "a failed conversion leaves no file");
}

#[test]
fn contacts_go_between_vcf_and_csv() {
    let d = dir("contacts");
    let src = d.join("book.vcf");
    std::fs::write(&src, "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Ada Lovelace\r\nTEL:123\r\nEMAIL:ada@example.org\r\nEND:VCARD\r\n").unwrap();
    let csv = convert(&src, "csv", &Tools::none()).unwrap();
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "name,phone,email,org\nAda Lovelace,123,ada@example.org,\n");
    let back = convert(&csv, "vcf", &Tools::none()).unwrap();
    assert!(std::fs::read_to_string(back).unwrap().contains("FN:Ada Lovelace\r\n"));
    let nameless = d.join("x.csv");
    std::fs::write(&nameless, "phone\n1\n").unwrap();
    assert!(convert(&nameless, "vcf", &Tools::none()).unwrap_err().contains("name"));
}

#[test]
fn lyrics_and_subtitles_convert_both_ways() {
    let d = dir("lrc");
    let src = d.join("song.lrc");
    std::fs::write(&src, "[ti:Song]\n[00:01.00]first\n[00:03.50]second\n[00:05.00]\n").unwrap();
    let srt = convert(&src, "srt", &Tools::none()).unwrap();
    assert_eq!(std::fs::read_to_string(&srt).unwrap(), "1\n00:00:01,000 --> 00:00:03,500\nfirst\n\n2\n00:00:03,500 --> 00:00:05,000\nsecond\n\n");
    let back = convert(&srt, "lrc", &Tools::none()).unwrap();
    assert_eq!(std::fs::read_to_string(back).unwrap(), "[00:01.00]first\n[00:03.50]second\n[00:05.00]\n");
}

#[test]
fn record_formats_are_offered_only_where_they_fit() {
    let none = Tools::none();
    assert_eq!(exts(&["/x/a.json"], &none), ["csv", "tsv", "jsonl", "vcf"]);
    assert_eq!(exts(&["/x/a.vcf"], &none), ["csv", "tsv", "json", "jsonl"]);
    let csv = exts(&["/x/a.csv"], &none);
    assert!(csv.contains(&"json") && csv.contains(&"vcf") && !csv.contains(&"xlsx"));
    assert!(!exts(&["/x/a.json"], &Tools::all()).contains(&"xlsx"), "json is not a sheet");
    assert!(exts(&["/x/a.json", "/x/b.srt"], &none).is_empty());
}
