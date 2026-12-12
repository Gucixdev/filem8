//! `Ui::pie`: a radial menu. The first twelve items sit on the inner ring, the next twenty-four on the ring outside it
//! and so on (a ring beyond the first has fixed slots, so a few items there never stretch round the whole circle); item 0 is on top and they go clockwise. An item with choices (`kids`) brings out a sub-wheel on the ring
//! beyond all the item rings, its choices centred on the parent. Moving over an item highlights it, a click picks it, a
//! click on the hub or outside closes the wheel. Keys: arrows and Tab turn the highlight, Enter or Space picks (or opens
//! the choices), Esc leaves the choices and then closes.
//!
//! One polar mapping (radius, angle clockwise from the top) serves the painting, the labels, the keys and the hit test.
use super::*;
use std::f32::consts::{PI, TAU};

/// Radius of the hub, in logical pixels.
pub const PIE_HUB: f32 = 44.0;
/// Width of a ring.
pub const PIE_RING: f32 = 84.0;
/// Items the inner ring holds; ring `k` holds `k` times as many.
pub const PIE_FIRST_RING: usize = 12;
const HUB: f32 = PIE_HUB;
const RING: f32 = PIE_RING;
/// a sub-wheel never packs its choices closer than a turn divided by this
const MIN_SLOTS: usize = 8;
/// space left between neighbouring sectors
const GAP: f32 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub struct PieItem {
    pub label: String,
    pub enabled: bool,
    /// choices of the sub-wheel, each with whether it can be picked
    pub kids: Vec<(String, bool)>,
}

impl PieItem {
    pub fn new(label: &str) -> PieItem {
        PieItem { label: label.to_string(), enabled: true, kids: Vec::new() }
    }
    pub fn disabled(mut self) -> PieItem {
        self.enabled = false;
        self
    }
    pub fn with_kids(mut self, kids: &[&str]) -> PieItem {
        self.kids = kids.iter().map(|k| (k.to_string(), true)).collect();
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieResp {
    Open,
    Dismiss,
    /// the top-level item, and the choice inside its sub-wheel when there was one
    Chosen(usize, Option<usize>),
}

/// How many sectors ring `k` (from 1) holds when it is full.
fn capacity(k: usize) -> usize {
    PIE_FIRST_RING * k
}

/// The ring (from 1), the slot on it and the sectors on that ring for item `i` of `n`. The inner ring is shared out
/// among its items; an outer ring keeps all its slots, empty or not.
fn place(i: usize, n: usize) -> (usize, usize, usize) {
    let (mut k, mut start) = (1, 0);
    loop {
        let here = (n - start).min(capacity(k));
        if i < start + here {
            return (k, i - start, if k == 1 { here } else { capacity(k) });
        }
        start += here;
        k += 1;
    }
}

fn rings(n: usize) -> usize {
    if n == 0 { 0 } else { place(n - 1, n).0 }
}

fn ring_of(r: f32) -> Option<usize> {
    (r >= HUB).then(|| 1 + ((r - HUB) / RING) as usize)
}

/// The angle of the middle of item `i` of `n`.
fn angle_of(i: usize, n: usize) -> f32 {
    let (_, slot, count) = place(i, n);
    slot as f32 * TAU / count as f32
}

/// Radius and angle (clockwise from the top, 0..TAU) of `p` around `c`.
fn polar(c: Vec2, p: Vec2) -> (f32, f32) {
    let (dx, dy) = (p.x - c.x, p.y - c.y);
    (dx.hypot(dy), dx.atan2(-dy).rem_euclid(TAU))
}

fn at_polar(c: Vec2, r: f32, a: f32) -> (f32, f32) {
    (c.x + r * a.sin(), c.y - r * a.cos())
}

/// The top-level item under radius `r`, angle `a`, when there are `n` items.
fn item_at(r: f32, a: f32, n: usize) -> Option<usize> {
    let k = ring_of(r)?;
    let start: usize = (1..k).map(capacity).sum();
    if k > rings(n) || start >= n {
        return None;
    }
    let count = if k == 1 { n.min(capacity(1)) } else { capacity(k) };
    let s = TAU / count as f32;
    let i = start + (((a + s / 2.0).rem_euclid(TAU) / s) as usize).min(count - 1);
    (i < n).then_some(i)
}

fn sub_step(m: usize) -> f32 {
    TAU / m.max(MIN_SLOTS) as f32
}

/// The choice under angle `a` of a sub-wheel of `m` choices centred on angle `parent`.
fn sub_at(a: f32, parent: f32, m: usize) -> Option<usize> {
    let d = (a - parent + PI).rem_euclid(TAU) - PI;
    let j = (d / sub_step(m) + (m as f32 - 1.0) / 2.0).round();
    (j >= 0.0 && (j as usize) < m).then_some(j as usize)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Region {
    Hub,
    Top(usize),
    Sub(usize),
}

fn region(c: Vec2, p: Vec2, items: &[PieItem], sub: Option<usize>) -> Option<Region> {
    let (r, a) = polar(c, p);
    if r < HUB {
        return Some(Region::Hub);
    }
    let n = items.len();
    if let Some(parent) = sub {
        if ring_of(r) == Some(rings(n) + 1) {
            return sub_at(a, angle_of(parent, n), items[parent].kids.len()).map(Region::Sub);
        }
    }
    item_at(r, a, n).map(Region::Top)
}

/// The wheel's outer radius: every item ring, and one more when anything has choices.
fn extent(items: &[PieItem]) -> f32 {
    let more = usize::from(items.iter().any(|i| !i.kids.is_empty()));
    HUB + RING * (rings(items.len()) + more) as f32
}

impl Ui {
    /// Radial menu around `pos` (pulled inside the window), drawn in the overlay layer; it takes every click while open.
    /// Call every frame while it is open. `hub` is the text in the middle.
    pub fn pie(&mut self, id: Id, pos: Vec2, items: &[PieItem], hub: &str) -> PieResp {
        let t = self.theme.clone();
        let n = items.len();
        if n == 0 {
            return PieResp::Dismiss;
        }
        let ext = extent(items);
        let c = v2(
            if self.size.x > 2.0 * ext + 8.0 { pos.x.clamp(ext + 4.0, self.size.x - ext - 4.0) } else { self.size.x / 2.0 },
            if self.size.y > 2.0 * ext + 8.0 { pos.y.clamp(ext + 4.0, self.size.y - ext - 4.0) } else { self.size.y / 2.0 },
        );
        self.popup_cur = Some(rect(c.x - ext, c.y - ext, 2.0 * ext, 2.0 * ext));
        let was = self.in_overlay;
        self.in_overlay = true;
        let saved_clips = std::mem::take(&mut self.clips);

        let none = |v: f32| (v >= 0.0).then_some(v as usize);
        let mut hi = none(*self.f(id, -1.0));
        let mut sub = none(*self.f(id.with(1), -1.0));
        let mut subhi = none(*self.f(id.with(2), -1.0));
        let first = *self.f(id.with(7), 0.0) == 0.0;
        *self.f(id.with(7), 0.0) = 1.0;
        let (pmx, pmy) = (*self.f(id.with(3), -1.0), *self.f(id.with(4), -1.0));
        let moved = pmx != self.mouse.x || pmy != self.mouse.y;
        *self.f(id.with(3), -1.0) = self.mouse.x;
        *self.f(id.with(4), -1.0) = self.mouse.y;

        let top_ok = |i: usize| items[i].enabled;
        let kid_ok = |p: usize, j: usize| items[p].kids[j].1;
        let reg = region(c, self.mouse, items, sub);
        if moved {
            match reg {
                Some(Region::Top(i)) => {
                    hi = Some(i);
                    subhi = None;
                    sub = (top_ok(i) && !items[i].kids.is_empty()).then_some(i);
                }
                Some(Region::Sub(j)) => {
                    if sub.is_some_and(|p| kid_ok(p, j)) {
                        subhi = Some(j);
                    }
                }
                _ => {}
            }
        }

        // keys
        let turn = |dir: isize, hi: &mut Option<usize>, sub: &mut Option<usize>, subhi: &mut Option<usize>| {
            if let (Some(p), Some(from)) = (*sub, *subhi) {
                let len = items[p].kids.len();
                for step in 1..=len {
                    let to = (from as isize + dir * step as isize).rem_euclid(len as isize) as usize;
                    if kid_ok(p, to) {
                        *subhi = Some(to);
                        return;
                    }
                }
            } else {
                let from = hi.unwrap_or(if dir > 0 { n - 1 } else { 0 });
                for step in 1..=n {
                    let to = (from as isize + dir * step as isize).rem_euclid(n as isize) as usize;
                    if top_ok(to) {
                        *hi = Some(to);
                        *sub = (!items[to].kids.is_empty()).then_some(to);
                        *subhi = None;
                        return;
                    }
                }
            }
        };
        let mut resp = PieResp::Open;
        if self.key_pressed(Key::Left) || self.key_pressed(Key::Up) {
            turn(-1, &mut hi, &mut sub, &mut subhi);
        }
        if self.key_pressed(Key::Right) || self.key_pressed(Key::Down) || self.key_pressed(Key::Tab) {
            turn(1, &mut hi, &mut sub, &mut subhi);
        }
        if self.key_pressed(Key::Enter) || self.key_pressed(Key::Space) {
            match (hi, sub, subhi) {
                (_, Some(p), Some(j)) => resp = PieResp::Chosen(p, Some(j)),
                (Some(i), _, _) if top_ok(i) && items[i].kids.is_empty() => resp = PieResp::Chosen(i, None),
                (Some(i), _, _) if top_ok(i) => {
                    sub = Some(i);
                    subhi = (0..items[i].kids.len()).find(|&j| kid_ok(i, j));
                }
                _ => {}
            }
        }
        if self.key_pressed(Key::Escape) {
            if sub.is_some() {
                sub = None;
                subhi = None;
            } else {
                resp = PieResp::Dismiss;
            }
        }
        // mouse
        if self.frame.release[0] {
            match reg {
                Some(Region::Top(i)) if top_ok(i) && items[i].kids.is_empty() => resp = PieResp::Chosen(i, None),
                Some(Region::Sub(j)) => {
                    if let Some(p) = sub.filter(|&p| kid_ok(p, j)) {
                        resp = PieResp::Chosen(p, Some(j));
                    }
                }
                Some(Region::Hub) => resp = PieResp::Dismiss,
                _ => {}
            }
        }
        let outside = polar(c, self.mouse).0 > ext;
        if !first && outside && (self.frame.press[0] || self.frame.press[1]) {
            resp = PieResp::Dismiss;
        }

        // painting
        {
            let o = self.out();
            o.cmds.push(Cmd::Shadow { r: rect(c.x - ext, c.y - ext, 2.0 * ext, 2.0 * ext), radius: ext, blur: 16.0, color: rgba(0, 0, 0, 90) });
        }
        let size = t.font_size - 1.0;
        let lh = text::line_height(size, false);
        let hi_top = hi;
        for (i, it) in items.iter().enumerate() {
            let (k, slot, count) = place(i, n);
            let (r0, r1) = (HUB + RING * (k - 1) as f32, HUB + RING * k as f32);
            let half = TAU / count as f32 / 2.0;
            let mid = slot as f32 * TAU / count as f32;
            let lit = hi_top == Some(i) && sub.is_none_or(|p| p == i) && subhi.is_none();
            let open = sub == Some(i);
            let fill = if lit { t.selection_bg } else if open { t.bg_alt.mix(t.selection_bg, 0.5) } else { t.bg_alt };
            // the gap is GAP pixels wide at the middle of the ring, whatever the radius
            let g_in = GAP / 2.0 / ((r0 + r1) / 2.0);
            self.out().sector((c.x, c.y), r0 + GAP / 2.0, r1 - GAP / 2.0, mid - half + g_in, mid + half - g_in, fill, Some((1.0, t.border)));
            let (lx, ly) = at_polar(c, (r0 + r1) / 2.0, mid);
            let w = text::measure(&it.label, size, false);
            let fg = if !it.enabled { t.fg_dim.with_alpha(120) } else if lit { t.selection_fg } else { t.fg };
            self.out().text(lx - w / 2.0, ly - lh / 2.0, &it.label, size, fg, false);
            if !it.kids.is_empty() {
                // a small arrow on the outer rim: this one brings out a sub-wheel
                let (a, b, d) = (at_polar(c, r1 - 17.0, mid - 0.13), at_polar(c, r1 - 8.0, mid), at_polar(c, r1 - 17.0, mid + 0.13));
                self.out().line(a, b, 2.0, fg);
                self.out().line(b, d, 2.0, fg);
            }
        }
        if let Some(p) = sub {
            let m = items[p].kids.len();
            let k = rings(n) + 1;
            let (r0, r1) = (HUB + RING * (k - 1) as f32, HUB + RING * k as f32);
            let parent = angle_of(p, n);
            let step = sub_step(m);
            for (j, (label, ok)) in items[p].kids.iter().enumerate() {
                let mid = parent + (j as f32 - (m as f32 - 1.0) / 2.0) * step;
                let lit = subhi == Some(j);
                let fill = if lit { t.selection_bg } else { t.bg_alt };
                let g = GAP / 2.0 / ((r0 + r1) / 2.0);
                self.out().sector((c.x, c.y), r0 + GAP / 2.0, r1 - GAP / 2.0, mid - step / 2.0 + g, mid + step / 2.0 - g, fill, Some((1.0, t.border)));
                let (lx, ly) = at_polar(c, (r0 + r1) / 2.0, mid);
                let w = text::measure(label, size, false);
                let fg = if !ok { t.fg_dim.with_alpha(120) } else if lit { t.selection_fg } else { t.fg };
                self.out().text(lx - w / 2.0, ly - lh / 2.0, label, size, fg, false);
            }
        }
        self.out().sector((c.x, c.y), 0.0, HUB - GAP / 2.0, 0.0, TAU, t.bg, Some((1.0, t.border)));
        let hw = text::measure(hub, size, true);
        self.out().text(c.x - hw / 2.0, c.y - lh / 2.0, hub, size, t.fg_dim, true);

        *self.f(id, -1.0) = hi.map_or(-1.0, |v| v as f32);
        *self.f(id.with(1), -1.0) = sub.map_or(-1.0, |v| v as f32);
        *self.f(id.with(2), -1.0) = subhi.map_or(-1.0, |v| v as f32);
        self.clips = saved_clips;
        self.in_overlay = was;
        if resp != PieResp::Open {
            for k in [0, 1, 2, 3, 4, 7] {
                self.floats.remove(&if k == 0 { id } else { id.with(k) });
            }
            self.focus_claimed = true;
        }
        resp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_go_clockwise_from_the_top_and_wrap() {
        let n = 8;
        let r = HUB + RING / 2.0;
        assert_eq!(item_at(r, 0.0, n), Some(0));
        assert_eq!(item_at(r, TAU / 8.0, n), Some(1));
        assert_eq!(item_at(r, PI, n), Some(4));
        assert_eq!(item_at(r, TAU - 0.01, n), Some(0), "just left of the top is still item 0");
        assert_eq!(item_at(HUB - 1.0, 0.0, n), None, "the hub is not an item");
        assert_eq!(item_at(HUB + RING + 5.0, 0.0, n), None, "no second ring for 8 items");
        assert_eq!(item_at(r, TAU / 12.0 * 1.0, 12), Some(1), "twelve items share the one ring");
    }

    #[test]
    fn more_than_eight_items_grow_a_ring_outward() {
        assert_eq!((rings(12), rings(13), rings(36), rings(37)), (1, 2, 2, 3));
        assert_eq!(place(12, 14), (2, 0, 24));
        assert_eq!(place(13, 14), (2, 1, 24));
        let r2 = HUB + RING * 1.5;
        assert_eq!(item_at(r2, 0.0, 14), Some(12));
        assert_eq!(item_at(r2, TAU / 24.0, 14), Some(13));
        assert_eq!(item_at(r2, PI, 14), None, "an empty slot of the outer ring is nothing, not the last item stretched");
    }

    #[test]
    fn a_sub_wheel_is_centred_on_its_parent() {
        let parent = TAU / 8.0 * 3.0;
        assert_eq!(sub_at(parent, parent, 3), Some(1));
        assert_eq!(sub_at(parent - sub_step(3), parent, 3), Some(0));
        assert_eq!(sub_at(parent + sub_step(3), parent, 3), Some(2));
        assert_eq!(sub_at(parent + 3.0 * sub_step(3), parent, 3), None);
        assert_eq!(sub_at(parent, parent, 4), Some(2), "an even count has no choice dead centre; the round picks the later one");
        assert!(sub_step(2) == TAU / MIN_SLOTS as f32, "a few choices stay close together");
    }

    #[test]
    fn the_picture_and_the_hit_test_agree() {
        // a point drawn at (radius, angle) is found again at that radius and angle
        let c = v2(300.0, 300.0);
        for a in [0.0, 1.0, 2.5, 4.0, 6.0] {
            let (x, y) = at_polar(c, 90.0, a);
            let (r, back) = polar(c, v2(x, y));
            assert!((r - 90.0).abs() < 1e-3 && (back - a).abs() < 1e-4, "{a}: {r} {back}");
        }
    }
}
