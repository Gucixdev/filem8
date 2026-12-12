//! Squarified treemap (Bruls, Huizing and van Wijk, 2000): tiles whose areas are proportional to the sizes, laid out in
//! rows along the shorter side of what is left so that they stay close to squares.
use crate::R;

/// One tile per size, in the order given; `sizes` must be sorted largest first. A size of 0 gets an empty tile.
pub fn squarify(sizes: &[u64], area: R) -> Vec<R> {
    let mut out = vec![R::default(); sizes.len()];
    let total: u64 = sizes.iter().sum();
    if total == 0 || area.w <= 0.0 || area.h <= 0.0 { return out; }
    let scale = (area.w as f64 * area.h as f64) / total as f64;
    let items: Vec<(usize, f64)> = sizes.iter().enumerate().filter(|(_, &s)| s > 0).map(|(i, &s)| (i, s as f64 * scale)).collect();
    let mut free = (area.x as f64, area.y as f64, area.w as f64, area.h as f64);
    let mut i = 0;
    while i < items.len() {
        let side = free.2.min(free.3);
        let mut j = i + 1;
        let mut sum = items[i].1;
        let mut worst = worst_ratio(&items[i..j], sum, side);
        while j < items.len() {
            let s2 = sum + items[j].1;
            let w2 = worst_ratio(&items[i..j + 1], s2, side);
            if w2 > worst { break; }
            sum = s2;
            worst = w2;
            j += 1;
        }
        // the row takes a strip of this thickness along the shorter side
        let thick = if side > 0.0 { sum / side } else { 0.0 };
        let (mut cx, mut cy) = (free.0, free.1);
        for &(idx, a) in &items[i..j] {
            let len = if thick > 0.0 { a / thick } else { 0.0 };
            let (w, h) = if free.2 >= free.3 { (thick, len) } else { (len, thick) };
            out[idx] = R { x: cx as f32, y: cy as f32, w: w as f32, h: h as f32 };
            if free.2 >= free.3 { cy += len; } else { cx += len; }
        }
        if free.2 >= free.3 { free.0 += thick; free.2 -= thick; } else { free.1 += thick; free.3 -= thick; }
        i = j;
    }
    out
}

fn worst_ratio(row: &[(usize, f64)], sum: f64, side: f64) -> f64 {
    let max = row.iter().map(|r| r.1).fold(0.0, f64::max);
    let min = row.iter().map(|r| r.1).fold(f64::MAX, f64::min);
    if sum <= 0.0 || min <= 0.0 { return f64::MAX; }
    ((side * side * max) / (sum * sum)).max((sum * sum) / (side * side * min))
}
