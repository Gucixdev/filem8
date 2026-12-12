use fm8_convert::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fm8-convert").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ppm(path: &Path, w: u32, h: u32) {
    let mut b = format!("P6\n{w} {h}\n255\n").into_bytes();
    b.extend((0..w * h * 3).map(|i| (i % 251) as u8));
    std::fs::write(path, b).unwrap();
}

fn tf(ext: &str) -> &'static Format { format(ext).unwrap() }

fn convert(src: &Path, ext: &str, tools: &Tools, set: &Settings) -> Result<PathBuf, String> {
    run(&plan(src, tf(ext), tools, set)?)
}

#[test]
fn own_image_to_png_and_resize() {
    let d = dir("own_png");
    let src = d.join("a.ppm");
    ppm(&src, 8, 4);
    let set = Settings { max_edge: Some(4), ..Settings::default() };
    let out = convert(&src, "png", &Tools::none(), &set).unwrap();
    let b = std::fs::read(&out).unwrap();
    let (f, w, h) = fm8_codec::dimensions(&b, "png").unwrap();
    assert_eq!((f, w, h), (fm8_codec::Format::Png, 4, 2));
    assert_eq!(out, d.join("a.png"));
}

#[test]
fn never_overwrites() {
    let d = dir("unique");
    let src = d.join("a.ppm");
    ppm(&src, 2, 2);
    let a = convert(&src, "png", &Tools::none(), &Settings::default()).unwrap();
    let b = convert(&src, "png", &Tools::none(), &Settings::default()).unwrap();
    let c = convert(&src, "png", &Tools::none(), &Settings::default()).unwrap();
    assert_eq!(a, d.join("a.png"));
    assert_eq!(b, d.join("a (1).png"));
    assert_eq!(c, d.join("a (2).png"));
    assert!(src.exists());
}

#[test]
fn out_dir_is_used() {
    let d = dir("outdir");
    let src = d.join("a.ppm");
    ppm(&src, 2, 2);
    let o = d.join("out");
    std::fs::create_dir(&o).unwrap();
    let set = Settings { out_dir: Some(o.clone()), ..Settings::default() };
    assert_eq!(convert(&src, "png", &Tools::none(), &set).unwrap(), o.join("a.png"));
}

#[test]
fn csv_tsv_roundtrip_with_quotes() {
    let d = dir("csv");
    let src = d.join("t.csv");
    std::fs::write(&src, "a,\"b,c\",\"say \"\"hi\"\"\"\n1,2,3\n").unwrap();
    let tsv = convert(&src, "tsv", &Tools::none(), &Settings::default()).unwrap();
    assert_eq!(std::fs::read_to_string(&tsv).unwrap(), "a\tb,c\tsay \"hi\"\n1\t2\t3\n");
    let o = d.join("o");
    std::fs::create_dir(&o).unwrap();
    let set = Settings { out_dir: Some(o), ..Settings::default() };
    let back = convert(&tsv, "csv", &Tools::none(), &set).unwrap();
    assert_eq!(std::fs::read_to_string(back).unwrap(), "a,\"b,c\",\"say \"\"hi\"\"\"\n1,2,3\n");
}

#[test]
fn options_hide_missing_tools_and_name_them() {
    let jpg = vec![PathBuf::from("/x/a.jpg")];
    let none = options(&jpg, &Tools::none());
    assert_eq!(none.iter().map(|c| c.target.ext).collect::<Vec<_>>(), ["png"]);
    assert_eq!(locked(&jpg, &Tools::none()), [Tool::Magick]);
    let all = options(&jpg, &Tools::all());
    assert!(all.iter().any(|c| c.target.ext == "webp") && all.iter().all(|c| c.target.ext != "jpg"));
    assert!(locked(&jpg, &Tools::all()).is_empty());
}

#[test]
fn mixed_kinds_have_no_common_target() {
    let mix = vec![PathBuf::from("/x/a.jpg"), PathBuf::from("/x/b.mp3")];
    assert!(options(&mix, &Tools::all()).is_empty());
    assert!(options(&[], &Tools::all()).is_empty());
    let same = vec![PathBuf::from("/x/a.jpg"), PathBuf::from("/x/b.png")];
    let o = options(&same, &Tools::all());
    assert!(o.iter().any(|c| c.target.ext == "png") && o.iter().any(|c| c.target.ext == "jpg"));
}

#[test]
fn no_route_is_an_error() {
    assert!(plan(Path::new("/x/a.mp3"), tf("png"), &Tools::all(), &Settings::default()).is_err());
    assert!(plan(Path::new("/x/a.jpg"), tf("webp"), &Tools::none(), &Settings::default()).is_err());
}

/// Real tools; when one is not installed the test says so and does nothing.
fn tool(t: Tool) -> Option<Tools> {
    let tools = Tools::detect();
    if tools.has(t) { Some(tools) } else { eprintln!("SKIPPED: {} not installed", t.name()); None }
}

#[test]
fn magick_png_to_jpg_with_option_like_name() {
    let Some(tools) = tool(Tool::Magick) else { return };
    let d = dir("magick");
    let src = d.join("-colorspace.ppm");
    ppm(&src, 16, 16);
    let out = convert(&src, "jpg", &tools, &Settings::default()).unwrap();
    let b = std::fs::read(out).unwrap();
    assert_eq!(fm8_codec::dimensions(&b, "jpg").map(|x| (x.1, x.2)), Some((16, 16)));
}

#[test]
fn ffmpeg_wav_to_flac_and_back_to_mp3() {
    let Some(tools) = tool(Tool::Ffmpeg) else { return };
    let d = dir("ffmpeg");
    let src = d.join("tone.wav");
    let ok = Command::new("ffmpeg").args(["-nostdin", "-loglevel", "error", "-f", "lavfi", "-i", "sine=d=0.2"])
        .arg(&src).status().unwrap().success();
    assert!(ok, "could not make the test tone");
    let flac = convert(&src, "flac", &tools, &Settings::default()).unwrap();
    assert_eq!(&std::fs::read(&flac).unwrap()[..4], b"fLaC");
    let mp3 = convert(&flac, "mp3", &tools, &Settings::default()).unwrap();
    assert!(std::fs::metadata(mp3).unwrap().len() > 100);
}

#[test]
fn failing_tool_reports_its_error() {
    let Some(tools) = tool(Tool::Ffmpeg) else { return };
    let d = dir("broken");
    let src = d.join("bad.wav");
    std::fs::write(&src, b"not audio").unwrap();
    let e = convert(&src, "flac", &tools, &Settings::default()).unwrap_err();
    assert!(e.contains("ffmpeg"), "{e}");
}
