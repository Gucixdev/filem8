//! The radial menu: what a mouse and a keyboard do to it, and that it is painted where the hit test looks.
use fm8_ui::*;
use std::f32::consts::{PI, TAU};

const W: u32 = 800;
const H: u32 = 600;
const C: Vec2 = Vec2 { x: 400.0, y: 300.0 };
const HUB: f32 = PIE_HUB;
const RING: f32 = PIE_RING;

fn items(n: usize) -> Vec<PieItem> {
    (0..n).map(|i| PieItem::new(&format!("Item{i}"))).collect()
}

fn at(c: Vec2, r: f32, a: f32) -> Vec2 {
    v2(c.x + r * a.sin(), c.y - r * a.cos())
}

struct Wheel {
    ui: Ui,
    items: Vec<PieItem>,
    pos: Vec2,
}

impl Wheel {
    fn new(items: Vec<PieItem>) -> Wheel {
        Wheel { ui: Ui::new(Theme::dark()), items, pos: C }
    }
    fn frame(&mut self, events: &[Event]) -> (PieResp, soft::Framebuffer) {
        let (items, pos) = (self.items.clone(), self.pos);
        let mut resp = PieResp::Open;
        let fb = render_frame(&mut self.ui, W, H, 1.0, 0.0, events, |ui| resp = ui.pie(Id::new("p"), pos, &items, "hub"));
        (resp, fb)
    }
    fn click(&mut self, p: Vec2) -> PieResp {
        self.frame(&[Event::MouseMove(p)]);
        self.frame(&[Event::MouseDown(Button::Left), Event::MouseUp(Button::Left)]).0
    }
    fn key(&mut self, k: Key) -> PieResp {
        self.frame(&[Event::Key(k, Mods::default())]).0
    }
}

#[test]
fn a_click_on_an_item_picks_it_and_the_hub_closes() {
    let mut w = Wheel::new(items(8));
    assert_eq!(w.frame(&[Event::MouseMove(C)]).0, PieResp::Open);
    assert_eq!(w.click(at(C, HUB + RING / 2.0, TAU / 8.0 * 3.0)), PieResp::Chosen(3, None));
    let mut w = Wheel::new(items(8));
    w.frame(&[Event::MouseMove(C)]);
    assert_eq!(w.click(C), PieResp::Dismiss);
}

#[test]
fn a_click_outside_closes_but_the_press_that_opened_it_does_not() {
    let mut w = Wheel::new(items(8));
    // the opening frame: the right press that asked for the wheel is still in the event list
    let first = w.frame(&[Event::MouseMove(v2(5.0, 5.0)), Event::MouseDown(Button::Right)]).0;
    assert_eq!(first, PieResp::Open, "the press that opens it is not a click outside");
    assert_eq!(w.frame(&[Event::MouseMove(v2(20.0, 20.0)), Event::MouseDown(Button::Left)]).0, PieResp::Dismiss);
}

#[test]
fn a_greyed_item_cannot_be_picked() {
    let mut its = items(8);
    its[2] = PieItem::new("Off").disabled();
    let mut w = Wheel::new(its);
    w.frame(&[Event::MouseMove(C)]);
    assert_eq!(w.click(at(C, HUB + RING / 2.0, TAU / 4.0)), PieResp::Open);
    assert_eq!(w.click(at(C, HUB + RING / 2.0, TAU / 8.0 * 3.0)), PieResp::Chosen(3, None));
}

#[test]
fn an_item_with_choices_brings_out_a_sub_wheel_and_a_choice_picks() {
    let mut its = items(8);
    its[0] = PieItem::new("Convert").with_kids(&["png", "jpg", "webp"]);
    let mut w = Wheel::new(its);
    w.frame(&[Event::MouseMove(C)]);
    // hover the parent (top), click on it: nothing is picked, the choices stay out
    assert_eq!(w.click(at(C, HUB + RING / 2.0, 0.0)), PieResp::Open);
    let step = TAU / 8.0;
    let sub_r = HUB + RING * 1.5;
    // the middle choice sits straight above the parent; one step to the right is the next
    assert_eq!(w.click(at(C, sub_r, 0.0)), PieResp::Chosen(0, Some(1)));
    let mut w2 = Wheel::new({
        let mut v = items(8);
        v[0] = PieItem::new("Convert").with_kids(&["png", "jpg", "webp"]);
        v
    });
    w2.frame(&[Event::MouseMove(at(C, HUB + RING / 2.0, 0.0))]);
    assert_eq!(w2.click(at(C, sub_r, step)), PieResp::Chosen(0, Some(2)));
}

#[test]
fn a_sub_wheel_goes_away_when_another_item_is_hovered() {
    let mut its = items(8);
    its[0] = PieItem::new("Convert").with_kids(&["png", "jpg"]);
    let mut w = Wheel::new(its);
    w.frame(&[Event::MouseMove(at(C, HUB + RING / 2.0, 0.0))]);
    w.frame(&[Event::MouseMove(at(C, HUB + RING / 2.0, TAU / 4.0))]);
    // outside the one ring the click would have hit a choice; now nothing is there
    assert_eq!(w.click(at(C, HUB + RING * 1.5, 0.0)), PieResp::Open);
}

#[test]
fn keys_turn_skip_greyed_items_open_choices_and_esc_steps_back() {
    let mut its = items(4);
    its[1] = PieItem::new("Off").disabled();
    its[2] = PieItem::new("Convert").with_kids(&["png", "jpg"]);
    let mut w = Wheel::new(its);
    w.frame(&[Event::MouseMove(C)]);
    assert_eq!(w.key(Key::Right), PieResp::Open); // 0
    assert_eq!(w.key(Key::Right), PieResp::Open); // skips 1, on 2: choices out
    assert_eq!(w.key(Key::Enter), PieResp::Open, "enter on an item with choices goes into them");
    assert_eq!(w.key(Key::Right), PieResp::Open); // jpg
    assert_eq!(w.key(Key::Enter), PieResp::Chosen(2, Some(1)));
    let mut w = Wheel::new({
        let mut v = items(4);
        v[2] = PieItem::new("Convert").with_kids(&["png", "jpg"]);
        v
    });
    w.frame(&[Event::MouseMove(C)]);
    w.key(Key::Right);
    w.key(Key::Right);
    w.key(Key::Right);
    assert_eq!(w.key(Key::Enter), PieResp::Open);
    assert_eq!(w.key(Key::Escape), PieResp::Open, "esc leaves the choices first");
    assert_eq!(w.key(Key::Escape), PieResp::Dismiss);
}

#[test]
fn near_a_corner_the_wheel_is_pulled_back_onto_the_screen() {
    let mut w = Wheel::new(items(8));
    w.pos = v2(3.0, 3.0);
    w.frame(&[Event::MouseMove(v2(3.0, 3.0))]);
    let ext = HUB + RING;
    let c = v2(ext + 4.0, ext + 4.0);
    assert_eq!(w.click(at(c, HUB + RING / 2.0, PI)), PieResp::Chosen(4, None));
}

#[test]
fn the_picture_is_where_the_hit_test_looks() {
    let mut w = Wheel::new(items(8));
    let (_, fb) = w.frame(&[Event::MouseMove(C)]);
    let t = Theme::dark();
    let px = |p: Vec2| fb.pixel(p.x as u32, p.y as u32);
    // the ring is filled, the hub is the window colour, outside the wheel is untouched
    let on = px(at(C, HUB + RING * 0.8, TAU / 8.0 * 2.0));
    assert_eq!((on.r, on.g, on.b), (t.bg_alt.r, t.bg_alt.g, t.bg_alt.b), "an unlit sector");
    let hub = px(at(C, 30.0, PI));
    assert_eq!((hub.r, hub.g, hub.b), (t.bg.r, t.bg.g, t.bg.b));
    let out = px(at(C, HUB + RING + 40.0, 1.0));
    assert_eq!((out.r, out.g, out.b), (t.bg.r, t.bg.g, t.bg.b), "{out:?}");
    // hovering lights exactly that sector
    let (_, fb) = w.frame(&[Event::MouseMove(at(C, HUB + RING / 2.0, TAU / 8.0 * 2.0))]);
    let lit = fb.pixel(at(C, HUB + RING * 0.8, TAU / 8.0 * 2.0).x as u32, at(C, HUB + RING * 0.8, TAU / 8.0 * 2.0).y as u32);
    assert_eq!((lit.r, lit.g, lit.b), (t.selection_bg.r, t.selection_bg.g, t.selection_bg.b));
    let other = fb.pixel(at(C, HUB + RING * 0.8, TAU / 8.0 * 5.0).x as u32, at(C, HUB + RING * 0.8, TAU / 8.0 * 5.0).y as u32);
    assert_eq!((other.r, other.g, other.b), (t.bg_alt.r, t.bg_alt.g, t.bg_alt.b));
}

#[test]
fn ten_items_with_choices_on_item_six_the_way_out_stays_open_and_the_last_item_is_on_the_same_ring() {
    // the shape of a file's wheel: Open Copy Cut Rename Trash Convert Picture Pack View More
    let mut its = items(10);
    its[5] = PieItem::new("Convert").with_kids(&["png", "jpg", "webp", "bmp"]);
    let mut w = Wheel::new(its);
    w.frame(&[Event::MouseMove(C)]);
    let parent = TAU / 10.0 * 5.0;
    // hover the item, then every radius up to the choices; a click there would have hit "View" when it was a ring of its own
    for r in [0.5, 0.9, 1.05, 1.3] {
        assert_eq!(w.frame(&[Event::MouseMove(at(C, HUB + RING * r, parent))]).0, PieResp::Open);
    }
    let step = TAU / 8.0;
    let want = parent + (2.0 - 1.5) * step;
    assert_eq!(w.click(at(C, HUB + RING * 1.5, want)), PieResp::Chosen(5, Some(2)));
    // the tenth item is next to the ninth on the same ring: one click, no second ring
    let mut w = Wheel::new(items(10));
    w.frame(&[Event::MouseMove(C)]);
    assert_eq!(w.click(at(C, HUB + RING / 2.0, TAU / 10.0 * 9.0)), PieResp::Chosen(9, None));
}
