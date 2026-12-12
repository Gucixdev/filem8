//! Bubble layout: one circle per size, area proportional to the size, packed together without overlapping. Each new
//! circle (largest first) goes where it touches two already placed ones and is closest to the middle; the middle is
//! measured so that a wide area gets a wide cluster. The result is scaled to fill the area.
use crate::{Circle, R};

/// One circle per size, in the order given, inside `area`. A size of 0 gets a circle of radius 0.
pub fn pack(sizes: &[u64], area: R) -> Vec<Circle> {
    let mut out = vec![Circle::default(); sizes.len()];
    let mut order: Vec<usize> = (0..sizes.len()).filter(|&i| sizes[i] > 0).collect();
    order.sort_by(|&a, &b| sizes[b].cmp(&sizes[a]).then(a.cmp(&b)));
    if order.is_empty() || area.w <= 0.0 || area.h <= 0.0 { return out; }
    let aspect = (area.w / area.h) as f64;
    // unit layout, radius = sqrt(size)
    let mut placed: Vec<(f64, f64, f64)> = vec![];
    for &i in &order {
        let r = (sizes[i] as f64).sqrt();
        let (x, y) = match placed.len() {
            0 => (0.0, 0.0),
            1 => (placed[0].2 + r, 0.0),
            _ => best_spot(&placed, r, aspect),
        };
        placed.push((x, y, r));
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y, r) in &placed { x0 = x0.min(x - r); y0 = y0.min(y - r); x1 = x1.max(x + r); y1 = y1.max(y + r); }
    let k = (area.w as f64 / (x1 - x0)).min(area.h as f64 / (y1 - y0));
    let (ox, oy) = (area.x as f64 + (area.w as f64 - (x1 - x0) * k) / 2.0, area.y as f64 + (area.h as f64 - (y1 - y0) * k) / 2.0);
    for (n, &i) in order.iter().enumerate() {
        let (x, y, r) = placed[n];
        out[i] = Circle { x: (ox + (x - x0) * k) as f32, y: (oy + (y - y0) * k) as f32, r: (r * k) as f32 };
    }
    out
}

/// Of the spots touching two placed circles and no third, the one nearest the middle of what is placed.
fn best_spot(placed: &[(f64, f64, f64)], r: f64, aspect: f64) -> (f64, f64) {
    let area: f64 = placed.iter().map(|c| c.2 * c.2).sum();
    let mx = placed.iter().map(|c| c.0 * c.2 * c.2).sum::<f64>() / area;
    let my = placed.iter().map(|c| c.1 * c.2 * c.2).sum::<f64>() / area;
    let free = |x: f64, y: f64| placed.iter().all(|c| ((x - c.0).powi(2) + (y - c.1).powi(2)).sqrt() >= c.2 + r - 1e-9);
    let cost = |x: f64, y: f64| ((x - mx) / aspect).powi(2) + (y - my).powi(2);
    let mut best: Option<(f64, f64, f64)> = None;
    let mut take = |x: f64, y: f64| {
        if !free(x, y) { return; }
        let c = cost(x, y);
        if best.map_or(true, |b| c < b.2) { best = Some((x, y, c)); }
    };
    for (a, p) in placed.iter().enumerate() {
        for q in &placed[a + 1..] {
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let d = (dx * dx + dy * dy).sqrt();
            let (ra, rb) = (p.2 + r, q.2 + r);
            if d > ra + rb || d < (ra - rb).abs() || d == 0.0 { continue; }
            // the two points at distance ra from p and rb from q
            let along = (ra * ra - rb * rb + d * d) / (2.0 * d);
            let h2 = ra * ra - along * along;
            if h2 < 0.0 { continue; }
            let h = h2.sqrt();
            let (ux, uy) = (dx / d, dy / d);
            let (bx, by) = (p.0 + ux * along, p.1 + uy * along);
            take(bx - uy * h, by + ux * h);
            take(bx + uy * h, by - ux * h);
        }
    }
    best.map(|b| (b.0, b.1)).unwrap_or_else(|| (placed.iter().map(|c| c.0 + c.2).fold(f64::MIN, f64::max) + r, my))
}
