//! Packing the selection into one archive: zip, jar, 7z, tar and its compressed forms, rar. The archive lands beside
//! the sources as `NAME.ext` (`NAME (1).ext` when that exists) and nothing is overwritten or appended to. A format
//! whose program is not installed is not offered. `rar` is WinRAR's command line program (proprietary, packing is
//! the only thing 7z cannot do); every other format needs only 7z or tar and the compressor it names.
use super::run::{unique, Plan};
use super::{split_name, Settings, Tool, Tools};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How { Zip, SevenZ, Tar(&'static [&'static str], Option<Tool>), Rar }

#[derive(Clone, Copy, Debug)]
pub struct PackFormat { pub ext: &'static str, pub label: &'static str, how: How }

/// Most used first: the wheel puts the head of this list nearest the top.
pub const PACK_FORMATS: &[PackFormat] = &[
    PackFormat { ext: "zip", label: "ZIP", how: How::Zip },
    PackFormat { ext: "7z", label: "7z", how: How::SevenZ },
    PackFormat { ext: "tar.gz", label: "TAR.GZ", how: How::Tar(&["-czf"], Some(Tool::Gzip)) },
    PackFormat { ext: "tar", label: "TAR", how: How::Tar(&["-cf"], None) },
    PackFormat { ext: "tar.xz", label: "TAR.XZ", how: How::Tar(&["-cJf"], Some(Tool::Xz)) },
    PackFormat { ext: "tar.bz2", label: "TAR.BZ2", how: How::Tar(&["-cjf"], Some(Tool::Bzip2)) },
    PackFormat { ext: "tar.zst", label: "TAR.ZST", how: How::Tar(&["--zstd", "-cf"], Some(Tool::Zstd)) },
    PackFormat { ext: "jar", label: "JAR", how: How::Zip },
    PackFormat { ext: "rar", label: "RAR", how: How::Rar },
];

fn available(f: &PackFormat, tools: &Tools) -> bool {
    match f.how {
        How::Zip | How::SevenZ => tools.has(Tool::SevenZip),
        How::Tar(_, z) => tools.has(Tool::Tar) && z.is_none_or(|z| tools.has(z)),
        How::Rar => tools.has(Tool::Rar),
    }
}

/// The archive formats that can be made on this machine (empty for an empty selection).
pub fn pack_options(paths: &[PathBuf], tools: &Tools) -> Vec<&'static PackFormat> {
    if paths.is_empty() { return Vec::new(); }
    PACK_FORMATS.iter().filter(|f| available(f, tools)).collect()
}

/// One archive of every path in `paths` (they must share a folder; the archive keeps names relative to it).
pub fn plan_pack(paths: &[PathBuf], fmt: &PackFormat, tools: &Tools, set: &Settings) -> Result<Plan, String> {
    if paths.is_empty() { return Err("nothing to pack".into()); }
    if !available(fmt, tools) { return Err(format!("packing {} needs a program that is not installed", fmt.label)); }
    let abs: Vec<PathBuf> = paths.iter().map(|p| std::path::absolute(p).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    let parent = abs[0].parent().ok_or("cannot pack the root folder")?.to_path_buf();
    if abs.iter().any(|p| p.parent() != Some(parent.as_path())) { return Err("the files are not in one folder".into()); }
    let stem = match abs.as_slice() {
        [one] if one.is_dir() => one.file_name().map(|n| n.to_string_lossy().into_owned()),
        [one] => Some(split_name(one).0),
        _ => parent.file_name().map(|n| n.to_string_lossy().into_owned()),
    }
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| "archive".into());
    let dir = set.out_dir.clone().unwrap_or_else(|| parent.clone());
    let dst = std::path::absolute(unique(&dir, &stem, fmt.ext)).map_err(|e| e.to_string())?;
    let names: Vec<String> = abs.iter().filter_map(|p| p.file_name()).map(|n| {
        let n = n.to_string_lossy().into_owned();
        if n.starts_with('-') { format!("./{n}") } else { n }
    }).collect();
    let d = dst.to_string_lossy().into_owned();
    let s = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let (prog, mut args, cwd) = match fmt.how {
        How::Zip => (tools.path(Tool::SevenZip), s(&["a", "-tzip", "-bd", "-y", &d]), Some(parent.clone())),
        How::SevenZ => (tools.path(Tool::SevenZip), s(&["a", "-t7z", "-bd", "-y", &d]), Some(parent.clone())),
        How::Rar => (tools.path(Tool::Rar), s(&["a", "-r", "-idq", &d]), Some(parent.clone())),
        How::Tar(flags, _) => {
            let mut a = s(flags);
            a.extend(s(&[&d, "-C", &parent.to_string_lossy(), "--"]));
            (tools.path(Tool::Tar), a, None)
        }
    };
    args.extend(names);
    Ok(Plan::pack(abs[0].clone(), dst, prog, args, cwd))
}
