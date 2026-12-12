//! Local, non-destructive conversion. `options` lists the targets reachable for a
//! selection, `plan` fixes one conversion, `run` executes it. Nothing is uploaded and
//! no source is touched: the result gets a new name beside the source (or in `out_dir`).
//! A route whose tool is not installed is hidden; `locked` says which tool would add routes.
mod run;

pub use run::{plan, run, Plan};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Image, Audio, Video, Data }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format { pub ext: &'static str, pub label: &'static str, pub kind: Kind }

/// Most common first: the pie menu puts the head of this list on its inner ring.
pub const FORMATS: &[Format] = &[
    Format { ext: "png", label: "PNG", kind: Kind::Image },
    Format { ext: "jpg", label: "JPG", kind: Kind::Image },
    Format { ext: "webp", label: "WebP", kind: Kind::Image },
    Format { ext: "bmp", label: "BMP", kind: Kind::Image },
    Format { ext: "gif", label: "GIF", kind: Kind::Image },
    Format { ext: "tiff", label: "TIFF", kind: Kind::Image },
    Format { ext: "ico", label: "ICO", kind: Kind::Image },
    Format { ext: "avif", label: "AVIF", kind: Kind::Image },
    Format { ext: "mp3", label: "MP3", kind: Kind::Audio },
    Format { ext: "wav", label: "WAV", kind: Kind::Audio },
    Format { ext: "flac", label: "FLAC", kind: Kind::Audio },
    Format { ext: "ogg", label: "OGG", kind: Kind::Audio },
    Format { ext: "opus", label: "Opus", kind: Kind::Audio },
    Format { ext: "m4a", label: "M4A", kind: Kind::Audio },
    Format { ext: "aac", label: "AAC", kind: Kind::Audio },
    Format { ext: "mp4", label: "MP4", kind: Kind::Video },
    Format { ext: "webm", label: "WebM", kind: Kind::Video },
    Format { ext: "mkv", label: "MKV", kind: Kind::Video },
    Format { ext: "mov", label: "MOV", kind: Kind::Video },
    Format { ext: "avi", label: "AVI", kind: Kind::Video },
    Format { ext: "csv", label: "CSV", kind: Kind::Data },
    Format { ext: "tsv", label: "TSV", kind: Kind::Data },
];

const IMAGE_IN: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tiff", "tif", "ico", "avif", "heic", "jxl", "svg",
    "tga", "qoi", "ppm", "pgm", "pbm", "hdr", "psd", "xcf", "exr",
];
const AUDIO_IN: &[&str] = &[
    "mp3", "wav", "flac", "ogg", "opus", "m4a", "aac", "aiff", "wma", "amr", "ape", "ac3", "wv",
];
const VIDEO_IN: &[&str] = &[
    "mp4", "webm", "mkv", "mov", "avi", "wmv", "flv", "mpeg", "mpg", "m4v", "ts", "3gp", "ogv",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool { Magick, Ffmpeg }

impl Tool {
    pub fn name(self) -> &'static str {
        match self { Tool::Magick => "ImageMagick", Tool::Ffmpeg => "FFmpeg" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend { Own, Tool(Tool) }

/// Tools found on PATH. `all()` is the "everything installed" view used by `locked`.
#[derive(Clone, Debug, Default)]
pub struct Tools { magick: Option<PathBuf>, ffmpeg: Option<PathBuf> }

impl Tools {
    pub fn detect() -> Tools {
        Tools {
            magick: which("magick").or_else(|| which("convert")),
            ffmpeg: which("ffmpeg"),
        }
    }
    pub fn none() -> Tools { Tools::default() }
    pub fn all() -> Tools {
        Tools { magick: Some("magick".into()), ffmpeg: Some("ffmpeg".into()) }
    }
    pub fn has(&self, t: Tool) -> bool { self.path(t).is_some() }
    pub(crate) fn path(&self, t: Tool) -> Option<&Path> {
        match t { Tool::Magick => self.magick.as_deref(), Tool::Ffmpeg => self.ffmpeg.as_deref() }
    }
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file())
}

pub fn ext_of(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn format(ext: &str) -> Option<&'static Format> { FORMATS.iter().find(|f| f.ext == ext) }

fn kind_of(ext: &str) -> Option<Kind> {
    if IMAGE_IN.contains(&ext) { Some(Kind::Image) }
    else if AUDIO_IN.contains(&ext) { Some(Kind::Audio) }
    else if VIDEO_IN.contains(&ext) { Some(Kind::Video) }
    else if ext == "csv" || ext == "tsv" { Some(Kind::Data) }
    else { None }
}

/// How `src` becomes `target`, or None when no route exists with these tools.
pub fn route(src: &Path, target: &Format, tools: &Tools) -> Option<Backend> {
    let s = ext_of(src);
    let from = kind_of(&s)?;
    let own_png = target.ext == "png" && own_decodes(&s);
    let backend = match (from, target.kind) {
        (Kind::Image, Kind::Image) if own_png => Backend::Own,
        (Kind::Image, Kind::Image) => Backend::Tool(Tool::Magick),
        (Kind::Audio, Kind::Audio) | (Kind::Video, Kind::Audio) | (Kind::Video, Kind::Video) => {
            Backend::Tool(Tool::Ffmpeg)
        }
        (Kind::Data, Kind::Data) => Backend::Own,
        _ => return None,
    };
    match backend {
        Backend::Tool(t) if !tools.has(t) => None,
        b => Some(b),
    }
}

fn own_decodes(ext: &str) -> bool {
    ["png", "jpg", "jpeg", "gif", "bmp", "qoi", "tga", "ppm", "pgm", "pbm", "tiff", "tif", "ico", "hdr"]
        .contains(&ext)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice { pub target: &'static Format, pub backend: Backend }

/// Targets every selected file can reach (files already in the target format are skipped).
/// A tool backend wins over Own when the files mix routes (it is the one that can be missing).
pub fn options(paths: &[PathBuf], tools: &Tools) -> Vec<Choice> {
    if paths.is_empty() { return Vec::new(); }
    FORMATS.iter().filter_map(|target| {
        let mut changed = None;
        for p in paths {
            if ext_of(p) == target.ext { continue; }
            let b = route(p, target, tools)?;
            if !matches!(changed, Some(Backend::Tool(_))) { changed = Some(b); }
        }
        changed.map(|backend| Choice { target, backend })
    }).collect()
}

/// Tools that are not installed but would add targets for this selection.
pub fn locked(paths: &[PathBuf], tools: &Tools) -> Vec<Tool> {
    let have: Vec<_> = options(paths, tools).iter().map(|c| c.target.ext).collect();
    let mut out = Vec::new();
    for c in options(paths, &Tools::all()) {
        if let Backend::Tool(t) = c.backend {
            if !have.contains(&c.target.ext) && !tools.has(t) && !out.contains(&t) { out.push(t); }
        }
    }
    out
}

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
