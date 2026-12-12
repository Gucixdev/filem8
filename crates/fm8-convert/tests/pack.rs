//! Packing a selection into one archive: real 7z and tar where installed (the test says SKIPPED otherwise), fake
//! scripts for rar (proprietary) and for a tool that fails.
use fm8_convert::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fm8-pack-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// docs/{a.txt, sub/b.txt, -dash.txt}
fn tree(tag: &str) -> (PathBuf, Vec<PathBuf>) {
    let root = tmp(tag).join("docs");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::write(root.join("a.txt"), "alpha").unwrap();
    std::fs::write(root.join("sub/b.txt"), "beta").unwrap();
    std::fs::write(root.join("-dash.txt"), "dash").unwrap();
    let sel = vec![root.join("a.txt"), root.join("sub"), root.join("-dash.txt")];
    (root, sel)
}

fn list(archive: &Path, tools: &Tools) -> String {
    let name = archive.file_name().unwrap().to_string_lossy().into_owned();
    let out = if name.contains(".tar") {
        Command::new("tar").arg("-tf").arg(archive).output().unwrap()
    } else {
        assert!(tools.has(Tool::SevenZip));
        Command::new("7z").args(["l", "-ba"]).arg(archive).output().unwrap()
    };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn every_installed_format_packs_files_and_folders_with_relative_names() {
    let tools = Tools::detect();
    let (root, sel) = tree("all");
    let formats = pack_options(&sel, &tools);
    assert!(!formats.is_empty() || { eprintln!("SKIPPED: no archiver installed"); true });
    for f in formats {
        if f.ext == "rar" { continue; }
        let plan = plan_pack(&sel, f, &tools, &Settings::default()).unwrap();
        let made = run(&plan).unwrap_or_else(|e| panic!("{}: {e}", f.ext));
        assert_eq!(made, root.join(format!("docs.{}", f.ext)), "a selection of several is named after its folder");
        let l = list(&made, &tools);
        for want in ["a.txt", "b.txt", "-dash.txt"] { assert!(l.contains(want), "{}: {want} missing in\n{l}", f.ext); }
        assert!(!l.contains(root.to_str().unwrap()), "{}: absolute path stored:\n{l}", f.ext);
    }
    assert!(sel.iter().all(|p| p.exists()), "the sources stay");
}

#[test]
fn a_second_pack_gets_a_new_name_and_one_file_is_named_after_itself() {
    let tools = Tools::detect();
    let Some(zip) = pack_options(&[PathBuf::from("x")], &tools).into_iter().find(|f| f.ext == "zip") else { eprintln!("SKIPPED: 7z"); return };
    let (root, _) = tree("names");
    let one = vec![root.join("a.txt")];
    let a = run(&plan_pack(&one, zip, &tools, &Settings::default()).unwrap()).unwrap();
    let b = run(&plan_pack(&one, zip, &tools, &Settings::default()).unwrap()).unwrap();
    assert_eq!((a, b), (root.join("a.zip"), root.join("a (1).zip")));
    let d = run(&plan_pack(&[root.join("sub")], zip, &tools, &Settings::default()).unwrap()).unwrap();
    assert_eq!(d, root.join("sub.zip"), "a folder keeps its whole name");
}

#[test]
fn a_missing_program_hides_the_format_and_refuses_the_plan() {
    let (_, sel) = tree("none");
    assert!(pack_options(&sel, &Tools::none()).is_empty());
    let zip = PACK_FORMATS.iter().find(|f| f.ext == "zip").unwrap();
    assert!(plan_pack(&sel, zip, &Tools::none(), &Settings::default()).is_err());
    assert!(pack_options(&[], &Tools::all()).is_empty(), "nothing selected, nothing to pack");
    // tar is there but its compressor is not: only the plain tar is offered
    let dir = tmp("bin");
    let fake = dir.join("tar");
    std::fs::write(&fake, "#!/bin/sh\n").unwrap();
    let only_tar = Tools::from_dirs(&[dir]);
    let got: Vec<_> = pack_options(&sel, &only_tar).iter().map(|f| f.ext).collect();
    assert_eq!(got, ["tar"]);
}

#[test]
fn files_from_two_folders_are_refused() {
    let (root, _) = tree("two");
    let zip = PACK_FORMATS.iter().find(|f| f.ext == "zip").unwrap();
    let e = plan_pack(&[root.join("a.txt"), root.join("sub/b.txt")], zip, &Tools::all(), &Settings::default()).unwrap_err();
    assert!(e.contains("one folder"), "{e}");
}

fn script(dir: &Path, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn rar_is_called_the_way_winrars_command_line_wants_it() {
    // fake rar: records its arguments and working folder, writes the archive
    let bin = tmp("fakerar");
    script(&bin, "rar", "echo \"$PWD|$@\" > \"$(dirname \"$4\")/rar.log\"; echo x > \"$4\"");
    let tools = Tools::from_dirs(&[bin]);
    let (root, sel) = tree("rar");
    let rar = pack_options(&sel, &tools).into_iter().find(|f| f.ext == "rar").expect("rar offered when found");
    let made = run(&plan_pack(&sel, rar, &tools, &Settings::default()).unwrap()).unwrap();
    assert_eq!(made, root.join("docs.rar"));
    let log = std::fs::read_to_string(root.join("rar.log")).unwrap();
    assert!(log.starts_with(&format!("{}|a -r -idq {}", root.display(), made.display())), "{log}");
    assert!(log.trim_end().ends_with("a.txt sub ./-dash.txt"), "names are relative, a leading dash is guarded: {log}");
}

#[test]
fn a_failed_pack_leaves_no_half_written_archive() {
    let bin = tmp("failing");
    script(&bin, "7z", "for last; do :; done; echo partial > \"$5\"; echo boom >&2; exit 2");
    let tools = Tools::from_dirs(&[bin]);
    let (root, sel) = tree("fail");
    let zip = PACK_FORMATS.iter().find(|f| f.ext == "zip").unwrap();
    let e = run(&plan_pack(&sel, zip, &tools, &Settings::default()).unwrap()).unwrap_err();
    assert!(e.contains("boom"), "{e}");
    assert!(!root.join("docs.zip").exists(), "the partial file is removed");
}
