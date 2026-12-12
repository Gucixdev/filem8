//! Executing one conversion: a `Plan` is fixed up front (output name chosen, nothing
//! overwritten), `run` does the work. Tools that cannot name their output (LibreOffice) or
//! need the files on disk (archives) work in a hidden folder beside the result, removed after.
use super::catalog::TAR_FAMILY;
use super::{data, split_name, subs, Backend, Format, Kind, Settings, Tool, Tools};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct Plan { pub src: PathBuf, pub dst: PathBuf, how: How }

#[derive(Clone, Debug)]
struct Step { prog: PathBuf, args: Vec<String>, cwd: Option<PathBuf> }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pack { Tar, TarGz, Zip, SevenZ }

#[derive(Clone, Debug)]
enum How {
    OwnImage { max_edge: Option<u32> },
    OwnData,
    OwnSubs,
    Cmd(Step),
    /// like `Cmd`, but a half-written output is removed when the tool fails
    Pack(Step),
    /// run `step` in `tmp`, then move `made` to the destination
    Staged { tmp: PathBuf, step: Step, made: PathBuf },
    /// unpack into `tmp`, pack what is there into the destination
    Archive { tmp: PathBuf, extract: Step, pack: Pack, packer: PathBuf },
}

impl Plan {
    pub(crate) fn pack(src: PathBuf, dst: PathBuf, prog: PathBuf, args: Vec<String>, cwd: Option<PathBuf>) -> Plan {
        Plan { src, dst, how: How::Pack(Step { prog, args, cwd }) }
    }

    pub(crate) fn command(src: PathBuf, dst: PathBuf, prog: PathBuf, args: Vec<String>) -> Plan {
        Plan { src, dst, how: How::Cmd(Step { prog, args, cwd: None }) }
    }

    /// The external command lines known before running (an archive's packing step is built after unpacking).
    pub fn commands(&self) -> Vec<(PathBuf, Vec<String>)> {
        match &self.how {
            How::Cmd(s) | How::Pack(s) | How::Staged { step: s, .. } | How::Archive { extract: s, .. } => {
                vec![(s.prog.clone(), s.args.clone())]
            }
            _ => Vec::new(),
        }
    }
}

fn lossy(p: &Path) -> String { p.to_string_lossy().into_owned() }
fn strs<const N: usize>(a: [&str; N]) -> Vec<String> { a.iter().map(|s| s.to_string()).collect() }

pub fn plan(src: &Path, target: &Format, tools: &Tools, set: &Settings) -> Result<Plan, String> {
    let backend = super::route(src, target, tools)
        .ok_or_else(|| format!("no route {} -> {}", super::ext_of(src), target.ext))?;
    let src = std::path::absolute(src).map_err(|e| e.to_string())?;
    let (stem, from) = split_name(&src);
    let dir = match &set.out_dir {
        Some(d) => d.clone(),
        None => src.parent().map(Path::to_path_buf).unwrap_or_else(|| ".".into()),
    };
    let dst = std::path::absolute(unique(&dir, &stem, target.ext)).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(".fm8-{}-{}", std::process::id(), dst.file_name().unwrap().to_string_lossy()));
    let (s, d, t) = (lossy(&src), lossy(&dst), target.ext);
    let cmd = |tool: Tool, args: Vec<String>| Step { prog: tools.path(tool), args, cwd: None };
    let how = match backend {
        Backend::Own if target.kind == Kind::Image => How::OwnImage { max_edge: set.max_edge },
        Backend::Own if target.kind == Kind::Subs => How::OwnSubs,
        Backend::Own => How::OwnData,
        Backend::Tool(Tool::Magick) => {
            let mut a = vec![s];
            if let Some(m) = set.max_edge { a.extend(["-resize".into(), format!("{m}x{m}>")]); }
            a.extend(["-quality".into(), set.quality.clamp(1, 100).to_string(), d]);
            How::Cmd(cmd(Tool::Magick, a))
        }
        Backend::Tool(Tool::Ffmpeg) => {
            let mut a = strs(["-nostdin", "-hide_banner", "-loglevel", "error", "-n", "-i"]);
            a.push(s);
            if target.kind == Kind::Audio { a.push("-vn".into()); }
            a.push(d);
            How::Cmd(cmd(Tool::Ffmpeg, a))
        }
        Backend::Tool(Tool::Pandoc) => {
            let (f, to) = (pandoc_name(&from, false), pandoc_name(t, true));
            let mut a = strs(["-f", f, "-t", to]);
            if t == "html" { a.push("-s".into()); }
            a.extend(["-o".into(), d, s]);
            How::Cmd(cmd(Tool::Pandoc, a))
        }
        Backend::Tool(Tool::Calibre) => How::Cmd(cmd(Tool::Calibre, vec![s, d])),
        Backend::Tool(Tool::Office) => {
            let filter = if t == "txt" { "txt:Text" } else { t };
            let out = tmp.join("out");
            let a = vec![
                "--headless".into(),
                format!("-env:UserInstallation=file://{}", lossy(&tmp.join("profile"))),
                "--convert-to".into(), filter.into(), "--outdir".into(), lossy(&out), s,
            ];
            How::Staged { tmp, step: cmd(Tool::Office, a), made: out.join(format!("{stem}.{t}")) }
        }
        Backend::Tool(Tool::Tar | Tool::SevenZip) => {
            let extract = if TAR_FAMILY.contains(&from.as_str()) {
                cmd(Tool::Tar, vec!["-xf".into(), s, "-C".into(), lossy(&tmp)])
            } else {
                cmd(Tool::SevenZip, vec!["x".into(), "-y".into(), "-bd".into(), format!("-o{}", lossy(&tmp)), "--".into(), s])
            };
            let (pack, packer) = match t {
                "tar" => (Pack::Tar, tools.path(Tool::Tar)),
                "tar.gz" => (Pack::TarGz, tools.path(Tool::Tar)),
                "zip" => (Pack::Zip, tools.path(Tool::SevenZip)),
                _ => (Pack::SevenZ, tools.path(Tool::SevenZip)),
            };
            How::Archive { tmp, extract, pack, packer }
        }
        // compressors and rar are used by packing only; no conversion route names them
        Backend::Tool(t) => return Err(format!("{} has no conversion route", t.name())),
    };
    Ok(Plan { src, dst, how })
}

/// What pandoc calls our extensions; html output must be told, an unknown one defaults to html.
fn pandoc_name(ext: &str, output: bool) -> &str {
    match ext {
        "md" => "markdown",
        "txt" if output => "plain",
        "txt" => "markdown",
        "htm" => "html",
        e => e,
    }
}

/// `name.ext`, else `name (1).ext`, `name (2).ext`...: an existing file is never replaced.
pub(crate) fn unique(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() { return first; }
    (1..).map(|n| dir.join(format!("{stem} ({n}).{ext}"))).find(|p| !p.exists()).unwrap()
}

pub fn run(p: &Plan) -> Result<PathBuf, String> {
    match &p.how {
        How::OwnImage { max_edge } => {
            let b = fs::read(&p.src).map_err(|e| e.to_string())?;
            let (_, mut img) = fm8_codec::decode(&b, &super::ext_of(&p.src))?;
            if let Some(m) = *max_edge {
                let (w, h) = fm8_codec::resize::fit(img.w, img.h, m);
                if (w, h) != (img.w, img.h) { img = fm8_codec::resize::resize(&img, w, h, false); }
            }
            create_new(&p.dst, &fm8_codec::png::encode(&img))?;
        }
        How::OwnData => {
            let text = fs::read_to_string(&p.src).map_err(|e| e.to_string())?;
            let out = data::convert(&text, &super::ext_of(&p.src), &super::ext_of(&p.dst))?;
            create_new(&p.dst, out.as_bytes())?;
        }
        How::OwnSubs => {
            let b = fs::read(&p.src).map_err(|e| e.to_string())?;
            let text = String::from_utf8(b).map_err(|_| "the subtitles are not UTF-8".to_string())?;
            let out = subs::convert(&text, &super::ext_of(&p.src), &super::ext_of(&p.dst))?;
            create_new(&p.dst, out.as_bytes())?;
        }
        How::Cmd(step) => exec(step)?,
        How::Pack(step) => if let Err(e) = exec(step) { let _ = fs::remove_file(&p.dst); return Err(e); },
        How::Staged { tmp, step, made } => {
            let r = (|| {
                fs::create_dir_all(tmp.join("out")).map_err(|e| e.to_string())?;
                exec(step)?;
                place(made, &p.dst)
            })();
            let _ = fs::remove_dir_all(tmp);
            r?;
        }
        How::Archive { tmp, extract, pack, packer } => {
            let r = (|| {
                fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
                exec(extract)?;
                let mut names: Vec<String> = fs::read_dir(tmp).map_err(|e| e.to_string())?
                    .filter_map(|e| e.ok()).map(|e| format!("./{}", e.file_name().to_string_lossy())).collect();
                if names.is_empty() { return Err("the archive is empty".to_string()); }
                names.sort();
                let d = lossy(&p.dst);
                let mut args = match pack {
                    Pack::Tar => strs(["-cf"]),
                    Pack::TarGz => strs(["-czf"]),
                    Pack::Zip => strs(["a", "-tzip", "-bd"]),
                    Pack::SevenZ => strs(["a", "-t7z", "-bd"]),
                };
                match pack {
                    Pack::Tar | Pack::TarGz => args.extend([d, "-C".into(), lossy(tmp), "--".into()]),
                    _ => args.extend(["--".into(), d]),
                }
                args.extend(names);
                let cwd = matches!(pack, Pack::Zip | Pack::SevenZ).then(|| tmp.clone());
                exec(&Step { prog: packer.clone(), args, cwd })
            })();
            let _ = fs::remove_dir_all(tmp);
            r?;
        }
    }
    match fs::metadata(&p.dst) {
        Ok(m) if m.len() > 0 => Ok(p.dst.clone()),
        _ => Err("the tool finished but wrote no output".into()),
    }
}

fn exec(s: &Step) -> Result<(), String> {
    let mut c = Command::new(&s.prog);
    c.args(&s.args).stdin(Stdio::null());
    if let Some(d) = &s.cwd { c.current_dir(d); }
    let out = c.output().map_err(|e| format!("{}: {e}", s.prog.display()))?;
    if out.status.success() { return Ok(()); }
    let err = String::from_utf8_lossy(&out.stderr);
    let msg = if err.trim().is_empty() { String::from_utf8_lossy(&out.stdout).into_owned() } else { err.into_owned() };
    let msg = msg.trim();
    let skip = msg.chars().count().saturating_sub(400);
    Err(format!("{}: {}", s.prog.display(), msg.chars().skip(skip).collect::<String>()))
}

/// Move a finished file into place without replacing anything: hard link, else copy.
fn place(from: &Path, to: &Path) -> Result<(), String> {
    if !from.is_file() { return Err("the tool finished but did not write its output".into()); }
    if fs::hard_link(from, to).is_ok() { return Ok(()); }
    let mut src = fs::File::open(from).map_err(|e| e.to_string())?;
    let mut dst = fs::OpenOptions::new().write(true).create_new(true).open(to).map_err(|e| e.to_string())?;
    std::io::copy(&mut src, &mut dst).map(|_| ()).map_err(|e| e.to_string())
}

fn create_new(path: &Path, data: &[u8]) -> Result<(), String> {
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())
}
