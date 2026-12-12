//! Local, non-destructive conversion. `options` lists the targets reachable for a
//! selection, `plan` fixes one conversion, `run` executes it. Nothing is uploaded and
//! no source is touched: the result gets a new name beside the source (or in `out_dir`).
//! A route whose tool is not installed is hidden; `locked` says which tool would add routes.
mod actions;
mod catalog;
mod data;
mod json;
mod pack;
mod run;
mod subs;
mod vcard;

pub use actions::{actions, plan_action, Action};
pub use catalog::{format, locked, options, route, Backend, Choice, Format, Kind, FORMATS};
pub use pack::{pack_options, plan_pack, PackFormat, PACK_FORMATS};
pub use run::{plan, run, Plan};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool { Magick, Ffmpeg, SevenZip, Tar, Pandoc, Office, Calibre, Gzip, Xz, Bzip2, Zstd, Rar }

impl Tool {
    pub const ALL: [Tool; 12] = [
        Tool::Magick, Tool::Ffmpeg, Tool::SevenZip, Tool::Tar, Tool::Pandoc, Tool::Office, Tool::Calibre,
        Tool::Gzip, Tool::Xz, Tool::Bzip2, Tool::Zstd, Tool::Rar,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Tool::Magick => "ImageMagick", Tool::Ffmpeg => "FFmpeg", Tool::SevenZip => "7-Zip",
            Tool::Tar => "tar", Tool::Pandoc => "Pandoc", Tool::Office => "LibreOffice",
            Tool::Calibre => "Calibre", Tool::Gzip => "gzip", Tool::Xz => "xz", Tool::Bzip2 => "bzip2",
            Tool::Zstd => "zstd", Tool::Rar => "rar (WinRAR)",
        }
    }
    /// Program names to look for, best first.
    fn programs(self) -> &'static [&'static str] {
        match self {
            Tool::Magick => &["magick", "convert"], Tool::Ffmpeg => &["ffmpeg"],
            Tool::SevenZip => &["7z", "7zz", "7za"], Tool::Tar => &["tar"], Tool::Pandoc => &["pandoc"],
            Tool::Office => &["soffice", "libreoffice"], Tool::Calibre => &["ebook-convert"],
            Tool::Gzip => &["gzip"], Tool::Xz => &["xz"], Tool::Bzip2 => &["bzip2"], Tool::Zstd => &["zstd"],
            Tool::Rar => &["rar"],
        }
    }
    fn index(self) -> usize { Tool::ALL.iter().position(|t| *t == self).unwrap() }
}

/// Tools found on disk. `all()` is the "everything installed" view used by `locked`.
#[derive(Clone, Debug, Default)]
pub struct Tools { found: [Option<PathBuf>; Tool::ALL.len()] }

impl Tools {
    pub fn detect() -> Tools {
        let path = std::env::var_os("PATH").unwrap_or_default();
        Tools::from_dirs(&std::env::split_paths(&path).collect::<Vec<_>>())
    }
    pub fn from_dirs(dirs: &[PathBuf]) -> Tools {
        let mut t = Tools::default();
        for tool in Tool::ALL {
            t.found[tool.index()] = tool.programs().iter()
                .find_map(|p| dirs.iter().map(|d| d.join(p)).find(|f| f.is_file()));
        }
        t
    }
    pub fn none() -> Tools { Tools::default() }
    pub fn all() -> Tools {
        let mut t = Tools::default();
        for tool in Tool::ALL { t.found[tool.index()] = Some(tool.programs()[0].into()); }
        t
    }
    pub fn has(&self, t: Tool) -> bool { self.found[t.index()].is_some() }
    pub(crate) fn path(&self, t: Tool) -> PathBuf {
        self.found[t.index()].clone().unwrap_or_else(|| t.programs()[0].into())
    }
}

const COMPOUND: [&str; 3] = ["tar.gz", "tar.xz", "tar.bz2"];

/// File name split into stem and lowercase extension; `a.tar.gz` is `a` + `tar.gz`.
pub fn split_name(p: &Path) -> (String, String) {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let lower = name.to_lowercase();
    for c in COMPOUND {
        if lower.ends_with(&format!(".{c}")) && name.len() > c.len() + 1 {
            return (name[..name.len() - c.len() - 1].to_string(), c.to_string());
        }
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    (stem, p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default())
}

pub fn ext_of(p: &Path) -> String { split_name(p).1 }

#[derive(Clone, Debug)]
pub struct Settings {
    /// 1..=100, images only.
    pub quality: u8,
    /// Longest image edge in pixels; None keeps the size.
    pub max_edge: Option<u32>,
    /// None saves beside each source.
    pub out_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self { Settings { quality: 90, max_edge: None, out_dir: None } }
}
