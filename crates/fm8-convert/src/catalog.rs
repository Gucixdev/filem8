//! What can become what: the format list, the input extensions per kind, and `route`.
use super::{ext_of, Tool, Tools};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Image, Audio, Video, Data, Archive, Doc, Sheet, Slide, Subs, Book }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format { pub ext: &'static str, pub label: &'static str, pub kind: Kind }

macro_rules! formats { ($($ext:literal $label:literal $kind:ident),* $(,)?) => {
    /// Most common first: the pie menu puts the head of this list on its inner ring.
    pub const FORMATS: &[Format] = &[$(Format { ext: $ext, label: $label, kind: Kind::$kind }),*];
}; }
formats! {
    "png" "PNG" Image, "jpg" "JPG" Image, "webp" "WebP" Image, "bmp" "BMP" Image, "gif" "GIF" Image,
    "tiff" "TIFF" Image, "ico" "ICO" Image, "avif" "AVIF" Image,
    "mp3" "MP3" Audio, "wav" "WAV" Audio, "flac" "FLAC" Audio, "ogg" "OGG" Audio, "opus" "Opus" Audio,
    "m4a" "M4A" Audio, "aac" "AAC" Audio,
    "mp4" "MP4" Video, "webm" "WebM" Video, "mkv" "MKV" Video, "mov" "MOV" Video, "avi" "AVI" Video,
    "pdf" "PDF" Doc, "docx" "DOCX" Doc, "doc" "DOC" Doc, "odt" "ODT" Doc, "rtf" "RTF" Doc, "txt" "TXT" Doc,
    "md" "Markdown" Doc, "html" "HTML" Doc,
    "xlsx" "XLSX" Sheet, "xls" "XLS" Sheet, "ods" "ODS" Sheet, "csv" "CSV" Data, "tsv" "TSV" Data,
    "json" "JSON" Data, "jsonl" "JSON Lines" Data, "vcf" "vCard" Data,
    "pptx" "PPTX" Slide, "ppt" "PPT" Slide, "odp" "ODP" Slide,
    "zip" "ZIP" Archive, "7z" "7Z" Archive, "tar" "TAR" Archive, "tar.gz" "TAR.GZ" Archive,
    "epub" "EPUB" Book, "mobi" "MOBI" Book, "azw3" "AZW3" Book, "fb2" "FB2" Book,
    "srt" "SRT" Subs, "vtt" "VTT" Subs, "ass" "ASS" Subs, "lrc" "LRC" Subs,
}

const IMAGE_IN: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "bmp", "gif", "tiff", "tif", "ico", "avif", "heic", "jxl", "svg",
    "tga", "qoi", "ppm", "pgm", "pbm", "hdr", "psd", "xcf", "exr",
];
const OWN_IMAGE: &[&str] =
    &["png", "jpg", "jpeg", "gif", "bmp", "qoi", "tga", "ppm", "pgm", "pbm", "tiff", "tif", "ico", "hdr"];
const AUDIO_IN: &[&str] =
    &["mp3", "wav", "flac", "ogg", "opus", "m4a", "aac", "aiff", "wma", "amr", "ape", "ac3", "wv"];
const VIDEO_IN: &[&str] =
    &["mp4", "webm", "mkv", "mov", "avi", "wmv", "flv", "mpeg", "mpg", "m4v", "ts", "3gp", "ogv"];
const DOC_IN: &[&str] = &["doc", "docx", "docm", "dotx", "odt", "rtf", "txt", "md", "html", "htm"];
const SHEET_IN: &[&str] = &["xlsx", "xlsm", "xls", "ods"];
const SLIDE_IN: &[&str] = &["ppt", "pptx", "pptm", "ppsx", "odp"];
pub(crate) const TAR_FAMILY: &[&str] = &["tar", "tar.gz", "tgz", "tar.xz", "txz", "tar.bz2", "tbz2"];
const ARCHIVE_IN: &[&str] = &["zip", "7z", "rar", "iso", "tar", "tar.gz", "tgz", "tar.xz", "txz", "tar.bz2", "tbz2"];
const SUBS_IN: &[&str] = &["srt", "vtt", "ass", "ssa", "lrc"];
const BOOK_IN: &[&str] = &["epub", "mobi", "azw3", "fb2"];

// What pandoc reads and writes among our formats, and what LibreOffice does.
const PANDOC_IN: &[&str] = &["docx", "odt", "rtf", "html", "htm", "md", "txt", "epub", "fb2"];
const PANDOC_OUT: &[&str] = &["docx", "odt", "rtf", "html", "md", "txt", "epub"];
const OFFICE_DOC_IN: &[&str] = &["doc", "docx", "docm", "dotx", "odt", "rtf", "txt", "html", "htm"];
const OFFICE_DOC_OUT: &[&str] = &["docx", "doc", "odt", "rtf", "txt", "html", "pdf"];

pub fn format(ext: &str) -> Option<&'static Format> { FORMATS.iter().find(|f| f.ext == ext) }

fn kind_of(ext: &str) -> Option<Kind> {
    let lists: [(&[&str], Kind); 9] = [
        (IMAGE_IN, Kind::Image), (AUDIO_IN, Kind::Audio), (VIDEO_IN, Kind::Video), (DOC_IN, Kind::Doc),
        (SHEET_IN, Kind::Sheet), (SLIDE_IN, Kind::Slide), (ARCHIVE_IN, Kind::Archive),
        (SUBS_IN, Kind::Subs), (BOOK_IN, Kind::Book),
    ];
    if super::data::EXTS.contains(&ext) { return Some(Kind::Data); }
    lists.iter().find(|(l, _)| l.contains(&ext)).map(|(_, k)| *k)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend { Own, Tool(Tool) }

/// Every way `src` -> `t`, best first, ignoring which tools are installed.
fn candidates(from: Kind, s: &str, target: &Format) -> Vec<Backend> {
    let t = target.ext;
    let mut c = Vec::new();
    let both = |a: &[&str], b: &[&str]| a.contains(&s) && b.contains(&t);
    match (from, target.kind) {
        (Kind::Image, Kind::Image) => {
            c.push(if t == "png" && OWN_IMAGE.contains(&s) { Backend::Own } else { Backend::Tool(Tool::Magick) })
        }
        (Kind::Audio, Kind::Audio) | (Kind::Video, Kind::Audio) | (Kind::Video, Kind::Video) => {
            c.push(Backend::Tool(Tool::Ffmpeg))
        }
        (Kind::Data, Kind::Data) if super::data::can(s, t) => c.push(Backend::Own),
        (Kind::Subs, Kind::Subs) => c.push(Backend::Own),
        (Kind::Archive, Kind::Archive) => {
            let tar = |e: &str| TAR_FAMILY.contains(&e);
            c.push(Backend::Tool(if tar(s) && tar(t) { Tool::Tar } else { Tool::SevenZip }));
        }
        (Kind::Doc, Kind::Doc) => {
            let office = both(OFFICE_DOC_IN, OFFICE_DOC_OUT);
            let pandoc = both(PANDOC_IN, PANDOC_OUT);
            // binary office formats keep their layout better through LibreOffice
            let binary = ["doc", "docx", "docm", "dotx", "odt", "rtf"].contains(&s);
            if office && binary { c.push(Backend::Tool(Tool::Office)); }
            if pandoc { c.push(Backend::Tool(Tool::Pandoc)); }
            if office && !binary { c.push(Backend::Tool(Tool::Office)); }
        }
        (Kind::Sheet, Kind::Sheet) | (Kind::Slide, Kind::Slide) => {
            c.push(Backend::Tool(Tool::Office))
        }
        (Kind::Data, Kind::Sheet) if s == "csv" => {
            c.push(Backend::Tool(Tool::Office))
        }
        (Kind::Sheet, Kind::Doc) | (Kind::Slide, Kind::Doc) if t == "pdf" => c.push(Backend::Tool(Tool::Office)),
        // one separator is enough for a first version: tsv from a sheet needs a filter option
        (Kind::Sheet, Kind::Data) if t == "csv" => c.push(Backend::Tool(Tool::Office)),
        (Kind::Book, Kind::Book) => c.push(Backend::Tool(Tool::Calibre)),
        (Kind::Book, Kind::Doc) => {
            if ["docx", "txt", "html"].contains(&t) { c.push(Backend::Tool(Tool::Calibre)); }
            if both(&["epub", "fb2"], PANDOC_OUT) { c.push(Backend::Tool(Tool::Pandoc)); }
        }
        (Kind::Doc, Kind::Book) => {
            if t == "epub" && PANDOC_IN.contains(&s) { c.push(Backend::Tool(Tool::Pandoc)); }
            if s != "doc" && s != "docm" && s != "dotx" { c.push(Backend::Tool(Tool::Calibre)); }
        }
        _ => {}
    }
    c
}

/// How `src` becomes `target`, or None when no route exists with these tools.
pub fn route(src: &Path, target: &Format, tools: &Tools) -> Option<Backend> {
    let s = ext_of(src);
    let from = kind_of(&s)?;
    candidates(from, &s, target).into_iter().find(|b| match b {
        Backend::Tool(t) => tools.has(*t),
        Backend::Own => true,
    })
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
        if let Backend::Tool(_) = c.backend {
            if have.contains(&c.target.ext) { continue; }
            // the first candidate every file would need that is missing
            for p in paths {
                let s = ext_of(p);
                if s == c.target.ext { continue; }
                if let Some(from) = kind_of(&s) {
                    for b in candidates(from, &s, c.target) {
                        if let Backend::Tool(t) = b {
                            if !tools.has(t) && !out.contains(&t) { out.push(t); }
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}
