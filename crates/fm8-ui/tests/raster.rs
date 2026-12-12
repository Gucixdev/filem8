//! The rasteriser's fast paths (solid interiors copied by the row) must draw what the plain distance formula draws.
use fm8_ui::*;

fn reference(w: u32, h: u32, bg: Color, cmds: &[Cmd], s: f32) -> Vec<[f32; 3]> {
    let mut px: Vec<[f32; 3]> = vec![[bg.r as f32, bg.g as f32, bg.b as f32]; (w * h) as usize];
    let mut blend = |x: u32, y: u32, c: Color, cov: f32| {
        let a = cov * c.a as f32 / 255.0;
        let p = &mut px[(y * w + x) as usize];
        for (i, v) in [c.r, c.g, c.b].into_iter().enumerate() { p[i] += (v as f32 - p[i]) * a; }
    };
    for c in cmds {
        match c {
            Cmd::Rect { r, color, radius, border } => {
                let (x, y, rw, rh) = (r.x * s, r.y * s, r.w * s, r.h * s);
                let rad = (radius * s).min(rw / 2.0).min(rh / 2.0).max(0.0);
                let (cx, cy, hx, hy) = (x + rw / 2.0, y + rh / 2.0, rw / 2.0 - rad, rh / 2.0 - rad);
                for py in 0..h { for pxx in 0..w {
                    let (dx, dy) = ((pxx as f32 + 0.5 - cx).abs() - hx, (py as f32 + 0.5 - cy).abs() - hy);
                    let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - rad;
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    if cov <= 0.0 { continue; }
                    if let Some((bw, bc)) = border {
                        let inner = (0.5 - (d + bw * s)).clamp(0.0, 1.0);
                        if color.a > 0 { blend(pxx, py, *color, inner); }
                        blend(pxx, py, *bc, cov - inner);
                    } else { blend(pxx, py, *color, cov); }
                } }
            }
            Cmd::Shadow { r, radius, blur, color } => {
                let (blur, rad) = (blur * s, radius * s);
                let (x, y, rw, rh) = (r.x * s, r.y * s, r.w * s, r.h * s);
                let (cx, cy, hx, hy) = (x + rw / 2.0, y + rh / 2.0, rw / 2.0 - rad, rh / 2.0 - rad);
                for py in 0..h { for pxx in 0..w {
                    let (dx, dy) = ((pxx as f32 + 0.5 - cx).abs() - hx, (py as f32 + 0.5 - cy).abs() - hy);
                    let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - rad;
                    let t = (1.0 - d / blur).clamp(0.0, 1.0);
                    blend(pxx, py, *color, t * t * (3.0 - 2.0 * t));
                } }
            }
            _ => unreachable!(),
        }
    }
    px
}

fn check(cmds: Vec<Cmd>, s: f32) {
    let (w, h) = (120u32, 90u32);
    let bg = rgba(30, 32, 40, 255);
    let mut dl = DrawList::default();
    dl.cmds = cmds.clone();
    let mut fb = soft::Framebuffer::new(w, h, bg);
    fb.render(&dl, s);
    let want = reference(w, h, bg, &cmds, s);
    let (mut worst, mut at) = (0.0f32, (0, 0));
    for y in 0..h { for x in 0..w {
        let g = fb.pixel(x, y);
        for (i, v) in [g.r, g.g, g.b].into_iter().enumerate() { let e = (v as f32 - want[(y * w + x) as usize][i]).abs(); if e > worst { worst = e; at = (x, y); } }
    } }
    assert!(worst <= 2.0, "worst channel difference {worst} at {at:?} for {cmds:?} at scale {s}");
}

#[test]
fn rect_fast_path_matches_the_distance_formula() {
    let c = rgba(200, 80, 40, 255);
    let half = rgba(200, 80, 40, 128);
    for (r, rad, color, border) in [
        (rect(10.0, 8.0, 90.0, 60.0), 0.0, c, None),
        (rect(10.3, 8.6, 90.4, 60.2), 6.0, c, None),
        (rect(10.0, 8.0, 90.0, 60.0), 12.0, half, None),
        (rect(10.0, 8.0, 90.0, 60.0), 8.0, c, Some((2.0, rgba(255, 255, 255, 255)))),
        (rect(10.0, 8.0, 90.0, 60.0), 0.0, Color::TRANSPARENT, Some((1.0, rgba(255, 255, 255, 255)))),
        (rect(-20.0, -10.0, 90.0, 60.0), 10.0, c, None),
        (rect(30.0, 20.0, 200.0, 200.0), 30.0, half, Some((3.0, rgba(10, 200, 10, 200)))),
        (rect(40.0, 30.0, 3.0, 3.0), 1.0, c, None),
        // circles and pills: the corners are the whole shape
        (rect(20.0, 10.0, 70.0, 70.0), 35.0, c, None),
        (rect(20.4, 10.7, 66.0, 66.0), 33.0, half, None),
        (rect(20.0, 10.0, 70.0, 70.0), 35.0, c, Some((2.0, rgba(255, 255, 255, 255)))),
        (rect(10.0, 30.0, 100.0, 24.0), 12.0, c, None),
        (rect(30.0, 10.0, 24.0, 70.0), 12.0, c, Some((1.5, rgba(255, 255, 255, 255)))),
        (rect(40.0, 30.0, 9.0, 9.0), 4.5, c, None),
        (rect(40.0, 30.0, 2.0, 2.0), 1.0, c, None),
    ] {
        for s in [1.0, 1.5, 2.0] { check(vec![Cmd::Rect { r, color, radius: rad, border }], s); }
    }
}

#[test]
fn shadow_fast_path_matches_the_distance_formula() {
    let k = rgba(0, 0, 0, 90);
    for (r, rad, blur) in [(rect(30.0, 20.0, 60.0, 40.0), 8.0, 12.0), (rect(20.0, 10.0, 80.0, 80.0), 40.0, 16.0), (rect(30.0, 20.0, 60.0, 40.0), 0.0, 6.0)] {
        for s in [1.0, 2.0] { check(vec![Cmd::Shadow { r, radius: rad, blur, color: k }], s); }
    }
}

#[test]
fn a_sector_covers_its_slice_and_not_the_rest() {
    let mut dl = DrawList::default();
    let white = rgba(255, 255, 255, 255);
    // a quarter ring at the top right: angles 0..TAU/4 clockwise from the top
    dl.sector((60.0, 60.0), 20.0, 50.0, 0.0, std::f32::consts::TAU / 4.0, white, None);
    let mut fb = soft::Framebuffer::new(120, 120, rgba(0, 0, 0, 255));
    fb.render(&dl, 1.0);
    let lit = |x: u32, y: u32| fb.pixel(x, y).r > 200;
    assert!(lit(85, 35), "inside the slice (up and right)");
    assert!(!lit(35, 35), "up and left is outside");
    assert!(!lit(85, 85), "down and right is outside");
    assert!(!lit(62, 58), "the hole in the middle");
    assert!(!lit(60 + 55, 60 - 5), "beyond the outer radius");
    // a whole turn is the whole ring, including the left side the box would miss
    let mut dl = DrawList::default();
    dl.sector((60.0, 60.0), 20.0, 50.0, 0.0, std::f32::consts::TAU, white, None);
    let mut fb = soft::Framebuffer::new(120, 120, rgba(0, 0, 0, 255));
    fb.render(&dl, 1.0);
    assert!(fb.pixel(15, 60).r > 200 && fb.pixel(60, 105).r > 200 && fb.pixel(105, 60).r > 200 && fb.pixel(60, 15).r > 200);
}
