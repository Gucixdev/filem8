use fm8_usage::{bubbles, treemap, Circle, R};

const AREA: R = R { x: 10.0, y: 20.0, w: 600.0, h: 400.0 };

fn overlap(a: R, b: R) -> f32 {
    let w = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let h = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

fn sizes(n: usize) -> Vec<u64> { (0..n).map(|i| 1_000_000 / (i as u64 + 1).pow(2) + 10 * (n - i) as u64).collect() }

#[test]
fn treemap_tiles_fill_the_area_in_proportion_without_overlap() {
    for n in [1, 2, 3, 7, 40, 300] {
        let s = sizes(n);
        let t = treemap::squarify(&s, AREA);
        let total: f64 = s.iter().sum::<u64>() as f64;
        let mut sum = 0.0;
        for (i, r) in t.iter().enumerate() {
            let want = AREA.w as f64 * AREA.h as f64 * s[i] as f64 / total;
            let got = r.w as f64 * r.h as f64;
            assert!((got - want).abs() <= want * 1e-3 + 0.05, "n={n} tile {i}: area {got} want {want}");
            assert!(r.x >= AREA.x - 0.01 && r.y >= AREA.y - 0.01 && r.x + r.w <= AREA.x + AREA.w + 0.01 && r.y + r.h <= AREA.y + AREA.h + 0.01, "n={n} tile {i} outside: {r:?}");
            sum += got;
        }
        assert!((sum - AREA.w as f64 * AREA.h as f64).abs() < 1.0, "n={n}: tiles cover {sum}");
        for i in 0..n { for j in i + 1..n { assert!(overlap(t[i], t[j]) < 0.05, "n={n}: tiles {i} and {j} overlap"); } }
    }
}

#[test]
fn treemap_keeps_tiles_close_to_squares() {
    let s = vec![6, 6, 4, 3, 2, 2, 1];
    let t = treemap::squarify(&s, R { x: 0.0, y: 0.0, w: 600.0, h: 400.0 });
    // the worked example of the paper: every aspect ratio stays below 3 (a plain slice-and-dice gives 10+ here)
    for r in &t { let a = (r.w / r.h).max(r.h / r.w); assert!(a < 3.0, "{r:?} aspect {a}"); }
}

#[test]
fn treemap_zero_sizes_and_empty_input() {
    let t = treemap::squarify(&[5, 0, 5], AREA);
    assert_eq!(t[1], R::default());
    assert!((t[0].w * t[0].h - t[2].w * t[2].h).abs() < 0.5);
    assert!(treemap::squarify(&[], AREA).is_empty());
    assert!(treemap::squarify(&[0, 0], AREA).iter().all(|r| *r == R::default()));
    assert!(treemap::squarify(&[1, 2], R { x: 0.0, y: 0.0, w: 0.0, h: 5.0 }).iter().all(|r| *r == R::default()));
}

fn inside(c: &Circle, a: R) -> bool { c.x - c.r >= a.x - 0.01 && c.y - c.r >= a.y - 0.01 && c.x + c.r <= a.x + a.w + 0.01 && c.y + c.r <= a.y + a.h + 0.01 }

#[test]
fn bubbles_do_not_overlap_stay_inside_and_scale_with_the_square_root() {
    for n in [1, 2, 3, 10, 60] {
        let s = sizes(n);
        let c = bubbles::pack(&s, AREA);
        for i in 0..n {
            assert!(inside(&c[i], AREA), "n={n} circle {i} outside: {:?}", c[i]);
            for j in i + 1..n {
                let d = ((c[i].x - c[j].x).powi(2) + (c[i].y - c[j].y).powi(2)).sqrt();
                assert!(d >= c[i].r + c[j].r - 0.01, "n={n}: circles {i} and {j} overlap ({d} < {})", c[i].r + c[j].r);
            }
            // radius^2 is proportional to size: compare with the first circle
            let want = c[0].r as f64 * ((s[i] as f64) / (s[0] as f64)).sqrt();
            assert!((c[i].r as f64 - want).abs() <= want * 1e-3 + 0.01, "n={n} circle {i}: r {} want {want}", c[i].r);
        }
    }
}

#[test]
fn bubbles_fill_a_wide_area_widely_and_are_deterministic() {
    let s = sizes(30);
    let wide = bubbles::pack(&s, R { x: 0.0, y: 0.0, w: 900.0, h: 300.0 });
    let (x0, x1) = wide.iter().fold((f32::MAX, f32::MIN), |a, c| (a.0.min(c.x - c.r), a.1.max(c.x + c.r)));
    let (y0, y1) = wide.iter().fold((f32::MAX, f32::MIN), |a, c| (a.0.min(c.y - c.r), a.1.max(c.y + c.r)));
    assert!((x1 - x0) > 1.5 * (y1 - y0), "cluster {}x{} in a 900x300 area", x1 - x0, y1 - y0);
    assert_eq!(wide, bubbles::pack(&s, R { x: 0.0, y: 0.0, w: 900.0, h: 300.0 }));
    assert!(bubbles::pack(&[0, 0], AREA).iter().all(|c| c.r == 0.0));
    assert!(bubbles::pack(&[], AREA).is_empty());
}

#[test]
fn bubbles_with_equal_sizes_and_with_a_huge_spread() {
    let c = bubbles::pack(&[7; 25], AREA);
    assert!(c.iter().all(|k| (k.r - c[0].r).abs() < 1e-3));
    let c = bubbles::pack(&[1_000_000_000_000, 1, 1, 1], AREA);
    assert!(c.iter().all(|k| inside(k, AREA)) && c[0].r > 100.0);
}
