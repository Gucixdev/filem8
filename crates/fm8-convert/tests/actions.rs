use fm8_convert::*;
use std::path::{Path, PathBuf};

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fm8-actions").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A 32x16 PNG made by our own converter from a PPM.
fn picture(d: &Path) -> PathBuf {
    let mut b = b"P6\n32 16\n255\n".to_vec();
    b.extend((0..32 * 16 * 3).map(|i| (i % 251) as u8));
    std::fs::write(d.join("p.ppm"), b).unwrap();
    let f = format("png").unwrap();
    run(&plan(&d.join("p.ppm"), f, &Tools::none(), &Settings::default()).unwrap()).unwrap()
}

fn size(p: &Path) -> (u32, u32) {
    let b = std::fs::read(p).unwrap();
    (u32::from_be_bytes(b[16..20].try_into().unwrap()), u32::from_be_bytes(b[20..24].try_into().unwrap()))
}

fn magick() -> Option<Tools> {
    let t = Tools::detect();
    if t.has(Tool::Magick) { Some(t) } else { eprintln!("SKIPPED: ImageMagick is not installed"); None }
}

#[test]
fn nothing_is_offered_without_magick_or_for_other_files() {
    let d = dir("offer");
    let png = picture(&d);
    assert!(actions(&[png.clone()], &Tools::none()).is_empty());
    assert!(plan_action(&png, Action::Resize, &Tools::none(), &Settings::default()).unwrap_err().contains("ImageMagick"));
    if let Some(t) = magick() {
        assert_eq!(actions(&[png.clone()], &t).len(), 5);
        let csv = d.join("a.csv");
        std::fs::write(&csv, "a,b\n").unwrap();
        assert!(actions(&[csv.clone()], &t).is_empty(), "a csv has no picture actions");
        assert!(actions(&[png, csv], &t).is_empty(), "one file the actions cannot take rules the whole selection out");
        assert!(actions(&[], &t).is_empty());
    }
}

#[test]
fn rotate_and_resize_keep_the_original_and_name_the_result() {
    let Some(t) = magick() else { return };
    let d = dir("do");
    let png = picture(&d);
    assert_eq!(size(&png), (32, 16));
    let out = run(&plan_action(&png, Action::RotateRight, &t, &Settings::default()).unwrap()).unwrap();
    assert_eq!(out.file_name().unwrap(), "p (rotated).png");
    assert_eq!(size(&out), (16, 32));
    let again = run(&plan_action(&png, Action::RotateLeft, &t, &Settings::default()).unwrap()).unwrap();
    assert_eq!(again.file_name().unwrap(), "p (rotated) (1).png", "a taken name is never replaced");
    let set = Settings { max_edge: Some(8), ..Settings::default() };
    let small = run(&plan_action(&png, Action::Resize, &t, &set).unwrap()).unwrap();
    assert_eq!(size(&small), (8, 4));
    // a shrink-only resize leaves a smaller picture alone
    let big = Settings { max_edge: Some(500), ..Settings::default() };
    assert_eq!(size(&run(&plan_action(&png, Action::Resize, &t, &big).unwrap()).unwrap()), (32, 16));
    assert_eq!(size(&png), (32, 16), "the original is untouched");
}

#[test]
fn strip_and_compress_produce_a_picture_beside_the_source() {
    let Some(t) = magick() else { return };
    let d = dir("strip");
    let png = picture(&d);
    for (a, name) in [(Action::StripMetadata, "p (clean).png"), (Action::Compress, "p (small).png")] {
        let out = run(&plan_action(&png, a, &t, &Settings::default()).unwrap()).unwrap();
        assert_eq!(out.file_name().unwrap(), name);
        assert_eq!(size(&out), (32, 16));
    }
    let out_dir = dir("elsewhere");
    let set = Settings { out_dir: Some(out_dir.clone()), ..Settings::default() };
    let moved = run(&plan_action(&png, Action::StripMetadata, &t, &set).unwrap()).unwrap();
    assert_eq!(moved.parent().unwrap(), out_dir);
}
