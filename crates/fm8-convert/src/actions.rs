//! Same-format jobs on pictures: resize, rotate, strip metadata, compress. The result lands
//! beside the source as `NAME (resized).ext` and never replaces it. They need ImageMagick.
use super::run::Plan;
use super::{split_name, Settings, Tool, Tools};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Resize, RotateRight, RotateLeft, StripMetadata, Compress }

/// Still formats a single ImageMagick call round-trips without dropping frames.
const STILL: &[&str] = &["png", "jpg", "webp", "bmp", "tiff"];
/// Longest edge when the settings name none.
const EDGE: u32 = 1920;

impl Action {
    pub const ALL: [Action; 5] = [Action::Resize, Action::RotateRight, Action::RotateLeft, Action::StripMetadata, Action::Compress];

    pub fn label(self) -> &'static str {
        match self {
            Action::Resize => "Resize",
            Action::RotateRight => "Rotate right",
            Action::RotateLeft => "Rotate left",
            Action::StripMetadata => "Strip metadata",
            Action::Compress => "Compress",
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Action::Resize => "resized",
            Action::RotateRight | Action::RotateLeft => "rotated",
            Action::StripMetadata => "clean",
            Action::Compress => "small",
        }
    }

    fn args(self, ext: &str, set: &Settings) -> Vec<String> {
        let s = |a: &[&str]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        match self {
            Action::Resize => { let e = set.max_edge.unwrap_or(EDGE); vec!["-resize".into(), format!("{e}x{e}>")] }
            Action::RotateRight => s(&["-rotate", "90"]),
            Action::RotateLeft => s(&["-rotate", "-90"]),
            Action::StripMetadata => s(&["-strip"]),
            Action::Compress if ext == "png" => s(&["-strip", "-define", "png:compression-level=9"]),
            Action::Compress => vec!["-strip".into(), "-quality".into(), set.quality.clamp(1, 100).to_string()],
        }
    }
}

fn still(p: &Path) -> bool { STILL.contains(&super::ext_of(p).as_str()) }

/// What can be done to every file of the selection (empty without ImageMagick).
pub fn actions(paths: &[PathBuf], tools: &Tools) -> Vec<Action> {
    if paths.is_empty() || !tools.has(Tool::Magick) || !paths.iter().all(|p| still(p)) { return Vec::new(); }
    Action::ALL.to_vec()
}

pub fn plan_action(src: &Path, action: Action, tools: &Tools, set: &Settings) -> Result<Plan, String> {
    if !tools.has(Tool::Magick) { return Err("needs ImageMagick (not installed)".into()); }
    if !still(src) { return Err(format!("{} cannot be changed here", super::ext_of(src))); }
    let src = std::path::absolute(src).map_err(|e| e.to_string())?;
    let (stem, ext) = split_name(&src);
    let dir = match &set.out_dir {
        Some(d) => d.clone(),
        None => src.parent().map(Path::to_path_buf).unwrap_or_else(|| ".".into()),
    };
    let dst = std::path::absolute(super::run::unique(&dir, &format!("{stem} ({})", action.suffix()), &ext)).map_err(|e| e.to_string())?;
    let mut a = vec![src.to_string_lossy().into_owned()];
    a.extend(action.args(&ext, set));
    a.push(dst.to_string_lossy().into_owned());
    Ok(Plan::command(src, dst, tools.path(Tool::Magick), a))
}
