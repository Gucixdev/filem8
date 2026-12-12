//! Executing one conversion: a `Plan` is fixed up front (output name chosen, nothing
//! overwritten), `run` does the work.
use super::{ext_of, route, Backend, Format, Kind, Settings, Tool, Tools};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct Plan { pub src: PathBuf, pub dst: PathBuf, how: How }

#[derive(Clone, Debug)]
enum How { OwnImage { max_edge: Option<u32> }, OwnData, Cmd(PathBuf, Vec<String>) }

pub fn plan(src: &Path, target: &Format, tools: &Tools, set: &Settings) -> Result<Plan, String> {
    let backend = route(src, target, tools)
        .ok_or_else(|| format!("no route {} -> {}", ext_of(src), target.ext))?;
    let src = std::path::absolute(src).map_err(|e| e.to_string())?;
    let dir = match &set.out_dir {
        Some(d) => d.clone(),
        None => src.parent().map(Path::to_path_buf).unwrap_or_else(|| ".".into()),
    };
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dst = std::path::absolute(unique(&dir, &stem, target.ext)).map_err(|e| e.to_string())?;
    let s = src.to_string_lossy().into_owned();
    let d = dst.to_string_lossy().into_owned();
    let how = match backend {
        Backend::Own if target.kind == Kind::Image => How::OwnImage { max_edge: set.max_edge },
        Backend::Own => How::OwnData,
        Backend::Tool(Tool::Magick) => {
            let mut a = vec![s];
            if let Some(m) = set.max_edge { a.extend(["-resize".into(), format!("{m}x{m}>")]); }
            a.extend(["-quality".into(), set.quality.clamp(1, 100).to_string(), d]);
            How::Cmd(tools.path(Tool::Magick).unwrap().to_path_buf(), a)
        }
        Backend::Tool(Tool::Ffmpeg) => {
            let mut a: Vec<String> = ["-nostdin", "-hide_banner", "-loglevel", "error", "-n", "-i"]
                .iter().map(|x| x.to_string()).collect();
            a.push(s);
            if target.kind == Kind::Audio { a.push("-vn".into()); }
            a.push(d);
            How::Cmd(tools.path(Tool::Ffmpeg).unwrap().to_path_buf(), a)
        }
    };
    Ok(Plan { src, dst, how })
}

/// `name.ext`, else `name (1).ext`, `name (2).ext`...: an existing file is never replaced.
fn unique(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() { return first; }
    (1..).map(|n| dir.join(format!("{stem} ({n}).{ext}"))).find(|p| !p.exists()).unwrap()
}

pub fn run(p: &Plan) -> Result<PathBuf, String> {
    match &p.how {
        How::OwnImage { max_edge } => {
            let b = fs::read(&p.src).map_err(|e| e.to_string())?;
            let (_, mut img) = fm8_codec::decode(&b, &ext_of(&p.src))?;
            if let Some(m) = *max_edge {
                let (w, h) = fm8_codec::resize::fit(img.w, img.h, m);
                if (w, h) != (img.w, img.h) { img = fm8_codec::resize::resize(&img, w, h, false); }
            }
            create_new(&p.dst, &fm8_codec::png::encode(&img))?;
        }
        How::OwnData => {
            let text = fs::read_to_string(&p.src).map_err(|e| e.to_string())?;
            let out = if ext_of(&p.dst) == "tsv" { csv_to_tsv(&text) } else { tsv_to_csv(&text) };
            create_new(&p.dst, out.as_bytes())?;
        }
        How::Cmd(prog, args) => {
            let out = Command::new(prog).args(args).stdin(Stdio::null()).output()
                .map_err(|e| format!("{}: {e}", prog.display()))?;
            if !out.status.success() {
                return Err(format!("{}: {}", prog.display(), String::from_utf8_lossy(&out.stderr).trim()));
            }
        }
    }
    match fs::metadata(&p.dst) {
        Ok(m) if m.len() > 0 => Ok(p.dst.clone()),
        _ => Err("the tool finished but wrote no output".into()),
    }
}

fn create_new(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())
}

fn parse_csv(t: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let (mut q, mut it) = (false, t.chars().peekable());
    while let Some(c) = it.next() {
        match (q, c) {
            (true, '"') if it.peek() == Some(&'"') => { cell.push('"'); it.next(); }
            (true, '"') => q = false,
            (false, '"') if cell.is_empty() => q = true,
            (false, ',') => row.push(std::mem::take(&mut cell)),
            (false, '\r') => {}
            (false, '\n') => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); }
            (_, c) => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row); }
    rows
}

/// Tabs and newlines inside a cell cannot live in a TSV: they become spaces.
fn csv_to_tsv(t: &str) -> String {
    parse_csv(t).iter().map(|r| {
        r.iter().map(|c| c.replace(['\t', '\n'], " ")).collect::<Vec<_>>().join("\t") + "\n"
    }).collect()
}

fn tsv_to_csv(t: &str) -> String {
    t.lines().map(|l| {
        l.split('\t').map(|c| {
            if c.contains([',', '"', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.to_string() }
        }).collect::<Vec<_>>().join(",") + "\n"
    }).collect()
}

