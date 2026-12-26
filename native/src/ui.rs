//! Immediate-mode widgets: a screen is a function that draws itself and answers clicks at the same time.
use crate::{gfx::*, theme::*};
use std::{collections::{HashMap, HashSet}, hash::{Hash, Hasher}, time::Instant};

pub type Id = u64;
pub fn id(v: impl Hash) -> Id { let mut h = std::hash::DefaultHasher::new(); v.hash(&mut h); h.finish() | 1 }

pub mod vk { pub const BACK: u16 = 8; pub const TAB: u16 = 9; pub const ENTER: u16 = 13; pub const ESC: u16 = 27; pub const SPACE: u16 = 32; pub const END: u16 = 35; pub const HOME: u16 = 36; pub const LEFT: u16 = 37; pub const UP: u16 = 38; pub const RIGHT: u16 = 39; pub const DOWN: u16 = 40; pub const DEL: u16 = 46; }

#[derive(Default, Clone)]
pub struct Input {
    pub mouse: (f32, f32), pub down: bool, pub pressed: bool, pub released: bool, pub double: bool, pub wheel: f32,
    pub ctrl: bool, pub shift: bool, pub keys: Vec<u16>, pub chars: Vec<u16>,
}
#[derive(Clone, Copy)]
struct Spring { x: f32, v: f32, seen: u32 }
#[derive(Default, Clone, Copy)]
struct Scroll { pos: f32, to: f32, max: f32, grab: Option<f32> }
#[derive(Default)]
struct Edit { id: Id, text: Vec<u16>, caret: usize, anchor: usize, dx: f32, blink: Option<Instant>, touched: bool }
struct Popup { id: Id, at: Rect, items: Vec<String>, sel: usize }
struct Bubble { at: Rect, text: String }

#[derive(Default)]
pub struct UiState {
    springs: HashMap<Id, Spring>,
    scrolls: HashMap<Id, Scroll>,
    times: HashMap<Id, (u64, Instant)>,
    active: Id,
    pub focus: Id,
    pub ring: bool, // show the focus ring: after keyboard use
    order: Vec<Id>,
    edit: Edit,
    popup: Option<Popup>,
    picked: Option<(Id, usize)>,
    note: Option<(Id, Bubble)>,
    tip: Option<(Id, Instant)>,
    frame: u32,
    pub caret: Option<(f32, f32)>, // where an input method should open
    pub cursor: Cursor,
    pub mini_open: HashSet<Id>,
    pub mini_draft: Option<(Id, String, String)>, // (field, item, digits typed so far)
    pub content: HashMap<Id, f32>, // height of scrolled content, known after drawing it
}
#[derive(Default, Clone, Copy, PartialEq)]
pub enum Cursor { #[default] Arrow, Hand, Text }
#[derive(Clone, Copy, PartialEq)]
pub enum Btn { Plain, On, Primary, Danger, Link }
#[derive(Default, Clone, Copy)]
pub struct Resp { pub hover: bool, pub held: bool, pub clicked: bool, pub focus: bool }
#[derive(Default, Clone, Copy)]
pub struct Typed { pub changed: bool, pub enter: bool, pub esc: bool, pub left: bool, pub up: i32 }

pub struct Ui<'a> {
    pub g: &'a mut Gfx, pub s: &'a mut UiState, pub i: &'a mut Input, pub th: &'static Theme, pub surf: &'a Surface,
    pub w: f32, pub h: f32, pub dt: f32, pub now: Instant,
    pub anim: bool,
    pub busy: bool,      // something is still moving
    pub wake: f32,       // seconds until a frame is needed anyway
    pub enabled: bool,   // false while something modal is on top
    pub click: bool,     // a button was pressed (Minecraft sound)
    pub view: Rect,      // visible part: clicks and drawing outside are ignored
    /// areas covered by something drawn later: what is below them gets no pointer
    pub masks: Vec<Rect>,
    tip: Option<Bubble>,
}

impl<'a> Ui<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(g: &'a mut Gfx, s: &'a mut UiState, i: &'a mut Input, th: &'static Theme, surf: &'a Surface, dt: f32, anim: bool) -> Ui<'a> {
        s.frame += 1;
        s.caret = None;
        s.cursor = Cursor::Arrow;
        let (w, h) = (surf.size.0 as f32 / surf.scale, surf.size.1 as f32 / surf.scale);
        if i.pressed { s.ring = false; if s.note.is_some() && s.popup.is_none() { s.note = None; } }
        if s.frame % 600 == 0 { let f = s.frame; s.springs.retain(|_, x| f - x.seen < 600); }
        // Tab walks through what was clickable in the last frame
        if let Some(p) = i.keys.iter().position(|k| *k == vk::TAB) {
            i.keys.remove(p);
            s.ring = true;
            let n = s.order.len();
            if n > 0 {
                let at = s.order.iter().position(|x| *x == s.focus);
                s.focus = s.order[match (at, i.shift) { (None, _) => 0, (Some(a), false) => (a + 1) % n, (Some(a), true) => (a + n - 1) % n }];
            }
        }
        if i.keys.iter().any(|k| matches!(*k, vk::UP | vk::DOWN)) { s.ring = true; }
        s.order.clear();
        Ui { g, s, i, th, surf, w, h, dt, now: Instant::now(), anim, busy: false, wake: f32::MAX, enabled: true, click: false, view: rect(0.0, 0.0, w, h), masks: vec![], tip: None }
    }
    pub fn mc(&self) -> bool { self.th.mc() }
    /// Pick a length for the wider, taller Minecraft font.
    pub fn m(&self, normal: f32, mc: f32) -> f32 { if self.mc() { mc } else { normal } }

    // ---------- movement ----------
    /// Follows `target` on a spring; `bounce` lets it overshoot. Starts at rest on first use.
    pub fn spring(&mut self, id: Id, target: f32, bounce: bool) -> f32 { self.spring_from(id, target, target, bounce) }
    pub fn spring_from(&mut self, id: Id, start: f32, target: f32, bounce: bool) -> f32 {
        let f = self.s.frame;
        let fresh = Spring { x: start, v: 0.0, seen: f };
        let s = self.s.springs.entry(id).or_insert(fresh);
        if f.wrapping_sub(s.seen) > 1 { *s = fresh; } // was gone: starts over
        s.seen = f;
        if !self.anim || self.th.mc() { (s.x, s.v) = (target, 0.0); return target; }
        let (k, c) = if bounce { (420.0, 24.0) } else { (380.0, 39.0) };
        let steps = (self.dt / 0.004).ceil().max(1.0);
        let h = self.dt / steps;
        for _ in 0..steps as u32 { s.v += (k * (target - s.x) - c * s.v) * h; s.x += s.v * h; }
        let small = 0.002 * (target - start).abs().max(1.0);
        if (s.x - target).abs() < small && s.v.abs() < small * 20.0 { (s.x, s.v) = (target, 0.0); } else { self.busy = true; }
        s.x
    }
    /// Set a spring moving from another value, e.g. a pop when a number changes.
    pub fn kick(&mut self, id: Id, x: f32) { let f = self.s.frame; self.s.springs.insert(id, Spring { x, v: 0.0, seen: f }); }
    /// Seconds since `value` last changed (None: it has not since this id appeared).
    pub fn since_change(&mut self, id: Id, value: u64) -> Option<f32> {
        let now = self.now;
        match self.s.times.get_mut(&id) {
            None => { self.s.times.insert(id, (value, now - std::time::Duration::from_secs(60))); None }
            Some(t) => { if t.0 != value { *t = (value, now); } let d = (now - t.1).as_secs_f32(); (d < 59.0).then_some(d) }
        }
    }
    pub fn clip(&mut self, r: Rect, f: impl FnOnce(&mut Self)) {
        let old = self.view;
        self.view = old.intersect(r);
        self.g.clip(self.view);
        f(self);
        self.g.unclip();
        self.view = old;
    }
    pub fn seen(&self, r: Rect) -> bool { r.bottom() > self.view.y && r.y < self.view.bottom() && r.right() > self.view.x && r.x < self.view.right() }

    // ---------- pointer and keyboard ----------
    pub fn hover(&self, r: Rect) -> bool { self.enabled && self.view.has(self.i.mouse) && r.has(self.i.mouse) && !self.masks.iter().any(|m| m.has(self.i.mouse)) && (self.s.active == 0 || !self.i.down || self.i.pressed) }
    pub fn key(&mut self, k: u16) -> bool {
        if !self.enabled { return false; }
        match self.i.keys.iter().position(|x| *x == k) { Some(p) => { self.i.keys.remove(p); true } None => false }
    }
    pub fn typing(&self) -> bool { self.s.edit.id != 0 && self.s.edit.id == self.s.focus }
    /// Clickable area. Inner areas have to be asked before the area around them.
    pub fn press(&mut self, id: Id, r: Rect) -> Resp {
        if self.enabled && self.seen(r) { self.s.order.push(id); }
        let hover = self.hover(r);
        if hover && self.s.cursor == Cursor::Arrow { self.s.cursor = Cursor::Hand; }
        if hover && self.i.pressed { self.s.active = id; self.s.focus = id; self.i.pressed = false; self.click = true; }
        let held = self.s.active == id && self.i.down;
        let mut clicked = false;
        if self.s.active == id && self.i.released { clicked = self.enabled && r.has(self.i.mouse); self.s.active = 0; }
        let focus = self.enabled && self.s.focus == id && self.s.ring;
        if focus && (self.key(vk::ENTER) || self.key(vk::SPACE)) { clicked = true; self.click = true; }
        Resp { hover: hover || (held && r.has(self.i.mouse)), held, clicked, focus }
    }
    fn ring(&self, r: Rect, rad: f32) { self.g.stroke(r.inset(-3.0), rad + 3.0, 2.0, if self.mc() { 0xffffffff } else { self.th.accent }); }
    /// Bubble with an explanation after resting on something.
    pub fn tip(&mut self, r: Rect, text: &str) {
        if !self.hover(r) || self.i.down { return; }
        let k = id((r.x as i32, r.y as i32, text));
        if self.s.tip.is_none_or(|t| t.0 != k) { self.s.tip = Some((k, self.now)); }
        let left = 0.55 - (self.now - self.s.tip.unwrap().1).as_secs_f32();
        if left > 0.0 { self.wake = self.wake.min(left); } else { self.tip = Some(Bubble { at: r, text: text.into() }); }
    }
    /// Small round "!" that explains the thing next to it when clicked.
    pub fn note(&mut self, x: f32, cy: f32, text: &str) -> f32 {
        let d = self.m(17.0, 20.0);
        let r = rect(x, cy - d / 2.0, d, d);
        let k = id(("note", text));
        let open = self.s.note.as_ref().is_some_and(|n| n.0 == k);
        let p = self.press(k, r.inset(-3.0));
        let on = p.hover || open;
        let c = if on { self.th.accent } else { self.th.faint };
        if self.mc() { self.sprite_button(r, on, false); self.g.text("!", r, Text::new(16.0, if on { 0xffffa0ff } else { 0xffffffff }).center()); }
        else {
            if on { self.g.round(r, d / 2.0, c); } else { self.g.stroke(r, d / 2.0, 1.5, c); }
            self.g.text("!", r, Text::new(11.5, if on { 0xffffffff } else { c }).bold().center());
        }
        if p.focus { self.ring(r, d / 2.0); }
        if p.clicked { self.s.note = if open { None } else { Some((k, Bubble { at: r, text: text.into() })) }; }
        else if open { self.s.note = Some((k, Bubble { at: r, text: text.into() })); }
        else if p.hover { self.tip(r.inset(-3.0), text); }
        d
    }

    // ---------- surfaces ----------
    pub fn background(&mut self) {
        let all = rect(0.0, 0.0, self.w, self.h);
        match self.th.kind { Kind::Mc => { self.g.tile(self.th.tile, all, 4.0); self.g.fill(all, self.th.shade); } Kind::Glass => self.g.draw_wallpaper(self.w, self.h), Kind::Flat => {} }
    }
    pub fn panel(&mut self, r: Rect, rad: f32) {
        match self.th.kind {
            Kind::Mc => { self.g.fill(r, 0x000000ff); let i = r.inset(2.0); self.g.fill(i, self.th.panel); self.bevel(i); }
            Kind::Glass => {
                let rad = rad * 1.8;
                self.g.frost(r, rad, self.w, self.h);
                self.g.round(r, rad, self.th.panel);
                self.g.stroke(r, rad, 1.0, 0xffffff24);
                self.shine(r, rad);
            }
            Kind::Flat => { self.g.round(r, rad, self.th.panel); self.g.stroke(r, rad, 1.0, self.th.line); }
        }
    }
    pub fn bevel(&self, i: Rect) {
        let (hi, lo) = (self.th.hi, self.th.lo);
        self.g.fill(rect(i.x, i.bottom() - 2.0, i.w, 2.0), lo);
        self.g.fill(rect(i.right() - 2.0, i.y, 2.0, i.h), lo);
        self.g.fill(rect(i.x, i.y, i.w - 2.0, 2.0), hi);
        self.g.fill(rect(i.x, i.y, 2.0, i.h - 2.0), hi);
    }
    /// Light along the upper edge of a glass pane.
    pub fn shine(&self, r: Rect, rad: f32) { self.g.gradient(rect(r.x + rad, r.y + 0.5, r.w - 2.0 * rad, 1.0), 0.0, (r.x, 0.0), (r.right(), 0.0), &[(0.0, 0xffffff30), (0.3, 0xffffff70), (1.0, 0xffffff28)]); }
    pub fn floating(&mut self, r: Rect, rad: f32) {
        self.g.shadow(r, rad, if self.th.dark { 1.0 } else { 0.45 });
        if self.th.glass() { self.g.round(r, rad, 0x1e2540f7); self.g.stroke(r, rad, 1.0, 0xffffff33); self.shine(r, rad); } else { self.panel(r, rad); }
    }
    fn sprite_button(&mut self, r: Rect, on: bool, down: bool) {
        let r = if down { r.shift(0.0, 2.0) } else { r };
        if !self.g.nine(if on { "ui/mc/button_highlighted" } else { "ui/mc/button" }, r, 3.0, 6.0) { self.g.fill(r, 0x000000ff); self.g.fill(r.inset(2.0), 0x6f6f6fff); }
        if down { self.g.fill(r, 0x00000044); }
    }
    pub fn icon(&mut self, name: &str, r: Rect, c: Color) { self.icon_turned(name, r, c, 0.0) }
    pub fn icon_turned(&mut self, name: &str, r: Rect, c: Color, turn: f32) {
        if self.mc() && !icon_is_shape(name) && self.g.image(&format!("ui/{name}"), rect(r.x.round(), r.y.round(), r.w.max(16.0), r.h.max(16.0)), 1.0, true) { return; }
        self.g.icon(icon_path(name), r, c, turn);
    }
    pub fn slot(&mut self, key: &str, name: &str, r: Rect, hot: bool) {
        if self.mc() { if self.th.dark { self.g.fill(r, 0x3a3a3eff); self.g.stroke(r, 0.0, 2.0, 0x1b1b1dff); } else if !self.g.image("ui/mc/slot", r, 1.0, true) { self.g.fill(r, 0x8b8b8bff); } }
        else { self.g.round(r, 8.0, self.th.panel2); self.g.stroke(r, 8.0, 1.0, self.th.line); }
        self.item_icon(key, name, r.inset(r.w * 0.125));
        if hot && self.mc() { self.g.image("ui/mc/slot_highlight", r.inset(-r.w / 6.0), 1.0, true); }
    }
    pub fn item_icon(&mut self, key: &str, name: &str, r: Rect) {
        if !key.starts_with(['?', 'c']) || !key.contains(['?', ':']) { if self.g.image(key, r, 1.0, r.w * self.surf.scale >= 32.0) { return; } }
        const PALETTE: [Color; 8] = [0xc9783fff, 0x5f9a45ff, 0x3f7fd0ff, 0x9b59b6ff, 0xd9822bff, 0x16a085ff, 0xc0392bff, 0x7f8c8dff];
        let h = name.chars().fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32));
        self.g.round(r, 4.0, PALETTE[(h % 8) as usize]);
        let first = name.trim().chars().next().unwrap_or('?').to_uppercase().to_string();
        self.g.text(&first, r, Text::new(r.h * 0.55, 0xffffffff).bold().center());
    }

    // ---------- buttons ----------
    pub fn btn_width(&mut self, icon: &str, label: &str) -> f32 {
        let t = if label.is_empty() { 0.0 } else { self.g.measure(label, Text::new(13.0, 0).bold()) };
        let i = if icon.is_empty() { 0.0 } else { 18.0 };
        t + i + if t > 0.0 && i > 0.0 { 7.0 } else { 0.0 } + if t > 0.0 { self.m(24.0, 20.0) } else { self.m(16.0, 14.0) }
    }
    pub fn button(&mut self, k: impl Hash, r: Rect, icon: &str, label: &str, kind: Btn) -> bool { self.button_as(id(k), r, icon, label, kind, Align::Center) }
    pub fn button_as(&mut self, id: Id, r: Rect, icon: &str, label: &str, kind: Btn, align: Align) -> bool {
        let p = self.press(id, r);
        if !self.seen(r) { return p.clicked; }
        let th = self.th;
        let squash = self.spring(id ^ 0x51, if p.held { 1.0 } else { 0.0 }, true);
        let hot = self.spring(id ^ 0x52, if p.hover { 1.0 } else { 0.0 }, false);
        let mut fg = match kind { Btn::Primary | Btn::Danger => 0xffffffff, Btn::On | Btn::Link => th.accent_ink, Btn::Plain => th.ink };
        let mut shadow = 0;
        let mut body = if th.mc() && p.held { r.shift(0.0, 2.0) } else { r };
        if !th.mc() && kind != Btn::Link { body = body.shift(0.0, -1.5 * hot * (1.0 - squash.clamp(0.0, 1.0))); }
        let b = r.scaled(1.0 - 0.07 * squash, 1.0 - 0.11 * squash).shift(0.0, body.y - r.y);
        let rad = if th.glass() { 99.0 } else { 8.0 };
        if kind == Btn::Link { if !th.mc() { self.g.round(r, 6.0, alpha(th.accent_soft, hot)); } else if p.hover { fg = if th.dark { 0xffffa0ff } else { th.ink }; } }
        else if th.mc() {
            self.sprite_button(r, p.hover || p.focus || kind != Btn::Plain, p.held);
            (fg, shadow) = (if kind == Btn::Danger { 0xff8c80ff } else if p.hover || kind == Btn::On { 0xffffa0ff } else { 0xffffffff }, 0x3f3f3fff);
        } else {
            match kind {
                Btn::Primary | Btn::Danger => { let c = if kind == Btn::Danger { th.danger } else { th.accent }; self.g.round(b, rad, mix(c, 0x000000ff, 0.14 * hot)); if th.glass() { self.shine(b, b.h / 2.0); } }
                Btn::On => self.g.round(b, rad, th.accent_soft),
                _ => { if th.glass() { self.g.round(b, rad, alpha(0xffffffff, 0.09 + 0.07 * hot)); self.g.stroke(b, rad, 1.0, 0xffffff24); self.shine(b, b.h / 2.0); } else { self.g.round(b, rad, mix(th.panel, th.panel2, hot)); self.g.stroke(b, rad, 1.0, th.line); } }
            }
        }
        if p.focus { self.ring(r, rad.min(r.h / 2.0)); }
        let t = Text::new(13.0, fg).bold().shadow(shadow);
        let tw = if label.is_empty() { 0.0 } else { self.g.measure(label, t) };
        let iw = if icon.is_empty() { 0.0 } else { 18.0 };
        let gap = if iw > 0.0 && tw > 0.0 { 7.0 } else { 0.0 };
        let pad = self.m(11.0, 9.0);
        let room = body.w - 2.0 * if tw > 0.0 { pad } else { 0.0 };
        let tw = tw.min(room - iw - gap);
        let x = if align == Align::Left { body.x + pad } else { body.x + (body.w - iw - gap - tw) / 2.0 };
        if iw > 0.0 { self.icon(icon, rect(x, body.cy() - 9.0, 18.0, 18.0), fg); }
        self.g.text(label, rect(x + iw + gap, body.y, tw + 1.0, body.h), t);
        p.clicked
    }

    /// Options with one highlight that glides to the chosen one, stretching on the way.
    pub fn seg_width(&mut self, items: &[String]) -> f32 { let pad = self.m(20.0, 18.0); items.iter().map(|t| self.g.measure(t, Text::new(13.0, 0).bold()) + pad).sum::<f32>() + self.m(4.0, 0.0) }
    pub fn seg(&mut self, k: impl Hash, x: f32, y: f32, h: f32, items: &[String], sel: usize) -> Option<usize> {
        let (k, th) = (id(k), self.th);
        let (w, pad, inset) = (self.seg_width(items), self.m(20.0, 18.0), self.m(2.0, 0.0));
        let rad = if th.glass() { 99.0 } else { 8.0 };
        if !th.mc() { self.g.round(rect(x, y, w, h), rad, th.seg); }
        let mut cells = vec![];
        let mut cx = x + inset;
        for t in items { let tw = self.g.measure(t, Text::new(13.0, 0).bold()) + pad; cells.push(rect(cx, y + inset, tw, h - 2.0 * inset)); cx += tw; }
        if !th.mc() {
            if let Some(c) = cells.get(sel) { let p = self.glide(k, *c, true); self.g.round(p, if th.glass() { 99.0 } else { 6.0 }, th.seg_on); if th.glass() { self.shine(p, p.h / 2.0); } else if !th.dark { self.g.stroke(p, 6.0, 1.0, 0x0f1b2d14); } }
        }
        let mut hit = None;
        for (n, c) in cells.iter().enumerate() {
            let p = self.press(k ^ id(n), *c);
            let on = n == sel;
            let mut t = Text::new(13.0, if on { th.accent_ink } else if p.hover { th.ink } else { th.muted }).bold().center();
            if th.mc() { self.sprite_button(*c, on || p.hover, p.held); t = t.color(if on || p.hover { 0xffffa0ff } else { 0xffffffff }).shadow(0x3f3f3fff); }
            let s = self.spring(k ^ id((n, 1)), if p.held { 1.0 } else { 0.0 }, true);
            self.g.text(&items[n], c.shift(0.0, if th.mc() && p.held { 2.0 } else { s }), t);
            if p.focus { self.ring(c.inset(3.0), 5.0); }
            if p.clicked && !on { hit = Some(n); }
        }
        hit
    }
    /// The leading edge moves on a faster spring than the trailing one, which gives the stretch.
    pub fn glide(&mut self, k: Id, to: Rect, across: bool) -> Rect {
        let (a, b) = if across { (to.x, to.right()) } else { (to.y, to.bottom()) };
        let last = self.s.springs.get(&(k ^ 0x71)).map_or(a, |s| s.x);
        let fwd = a >= last;
        let (a, b) = (self.spring(k ^ 0x71, a, !fwd), self.spring(k ^ 0x72, b, fwd));
        if across { rect(a, to.y, (b - a).max(4.0), to.h) } else { rect(to.x, a, to.w, (b - a).max(4.0)) }
    }
    pub fn switch(&mut self, k: impl Hash, x: f32, cy: f32, on: bool) -> bool {
        let k = id(k);
        let (w, h) = if self.mc() { (32.0, 32.0) } else { (44.0, 26.0) };
        let r = rect(x, cy - h / 2.0, w, h);
        let p = self.press(k, r);
        if self.mc() { self.mc_check(r, on, p.hover); }
        else {
            let v = self.spring(k, on as u8 as f32, true);
            let speed = self.s.springs.get(&k).map_or(0.0, |s| s.v.abs() / 14.0).min(1.0);
            let hold = self.spring(k ^ 3, p.held as u8 as f32, false);
            self.g.round(r, 99.0, mix(self.th.edge, self.th.accent, v));
            let tw = 20.0 + 6.0 * hold + 9.0 * speed;
            let th = 20.0 - 5.0 * speed;
            let x = r.x + 3.0 + (w - 6.0 - tw) * v.clamp(-0.1, 1.1);
            self.g.round(rect(x, r.cy() - th / 2.0, tw, th), 99.0, 0xffffffff);
        }
        if p.focus { self.ring(r, 13.0); }
        p.clicked
    }
    fn mc_check(&mut self, r: Rect, on: bool, hot: bool) {
        let n = match (on, hot) { (false, false) => "ui/mc/checkbox", (false, true) => "ui/mc/checkbox_highlighted", (true, false) => "ui/mc/checkbox_selected", _ => "ui/mc/checkbox_selected_highlighted" };
        if !self.g.image(n, r, 1.0, true) { self.g.fill(r, 0x000000ff); if on { self.g.fill(r.inset(5.0), 0xffffffff); } }
    }
    pub fn checkbox(&mut self, id: Id, r: Rect, on: bool, opacity: f32) -> bool {
        let p = self.press(id, r.inset(-4.0));
        self.check_mark(id, r, on, p.hover, if p.focus { 1.0 } else { opacity });
        if p.focus { self.ring(r, 4.0); }
        p.clicked
    }
    pub fn check_mark(&mut self, id: Id, r: Rect, on: bool, hot: bool, opacity: f32) {
        if opacity < 0.02 { return; }
        if self.mc() { return self.mc_check(r, on, hot); }
        let v = self.spring(id ^ 9, on as u8 as f32, true).clamp(0.0, 1.3);
        let b = r.scaled(0.85 + 0.15 * if on { v } else { 1.0 }, 0.85 + 0.15 * if on { v } else { 1.0 });
        self.g.stroke(b, 4.0, 1.5, alpha(if hot { self.th.accent } else { self.th.faint }, opacity));
        if v > 0.05 { self.g.round(b, 4.0, alpha(self.th.accent, v.min(1.0))); self.icon("check", b.inset(1.0).scaled(v.min(1.1), v.min(1.1)), 0xffffffff); }
    }
    pub fn slider(&mut self, k: impl Hash, r: Rect, v: f32, lo: f32, hi: f32) -> Option<f32> {
        let k = id(k);
        let p = self.press(k, r);
        let t = (v - lo) / (hi - lo);
        let step = |t: f32| ((lo + t.clamp(0.0, 1.0) * (hi - lo)) * 20.0).round() / 20.0;
        let knob = self.m(18.0, 16.0);
        let x = r.x + (r.w - knob) * t;
        if self.mc() {
            self.g.nine("ui/mc/slider", r, 3.0, 6.0);
            self.g.nine(if p.hover || p.held { "ui/mc/slider_handle_highlighted" } else { "ui/mc/slider_handle" }, rect(x, r.y, knob, r.h), 2.0, 4.0);
        } else {
            self.g.round(rect(r.x, r.cy() - 3.0, r.w, 6.0), 3.0, self.th.edge);
            self.g.round(rect(r.x, r.cy() - 3.0, x - r.x + knob / 2.0, 6.0), 3.0, self.th.accent);
            let s = self.spring(k, if p.held { 1.18 } else { 1.0 }, true);
            self.g.circle(x + knob / 2.0, r.cy(), knob / 2.0 * s, self.th.accent);
        }
        if p.focus { self.ring(r, 8.0); if self.key(vk::RIGHT) { return Some(step(t + 0.077)); } if self.key(vk::LEFT) { return Some(step(t - 0.077)); } }
        (p.held && self.i.down).then(|| step((self.i.mouse.0 - r.x - knob / 2.0) / (r.w - knob))).filter(|n| (n - v).abs() > 0.001)
    }
    /// Progress bar. A light sweeps over it once whenever the value changes.
    pub fn bar(&mut self, k: impl Hash, r: Rect, value: f64) {
        let k = id(k);
        let v = self.spring(k, value as f32, false).clamp(0.0, 1.0);
        if self.mc() {
            self.g.fill(r, 0x000000ff);
            let i = r.inset(2.0);
            self.g.fill(i, 0x1d1d1dff);
            let f = rect(i.x, i.y, (i.w * v).round(), i.h);
            for (a, b, c) in [(0.0, 0.3, 0xa6e34bff), (0.3, 0.7, 0x7fbf2eff), (0.7, 1.0, 0x4f8a16ff)] { self.g.fill(rect(f.x, f.y + f.h * a, f.w, f.h * (b - a)), c); }
            return;
        }
        self.g.round(r, 99.0, if self.th.glass() { 0x00000059 } else { self.th.line });
        let f = rect(r.x, r.y, (r.w * v).max(if value > 0.0 { r.h } else { 0.0 }), r.h);
        if f.w <= 0.0 { return; }
        self.g.round(f, 99.0, self.th.accent);
        if let Some(t) = self.since_change(k, value.to_bits()).filter(|t| *t < 1.35 && self.anim) {
            self.busy = true;
            let (c, half) = (f.x - f.w * 0.3 + f.w * 1.6 * ((t - 0.25) / 1.1).clamp(0.0, 1.0), (f.w * 0.3).max(8.0));
            self.g.gradient(f, 99.0, (c - half, 0.0), (c + half, 0.0), &[(0.0, 0xffffff00), (0.5, 0xffffff80), (1.0, 0xffffff00)]);
        }
    }

    // ---------- text fields ----------
    /// `r` is the text area; the caller draws the frame.
    pub fn edit(&mut self, k: Id, r: Rect, text: &mut String, hint: &str, style: Text) -> Typed {
        let mut out = Typed::default();
        if self.enabled { self.s.order.push(k); }
        let focused = self.enabled && self.s.focus == k;
        let enc = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        if focused && self.s.edit.id != k { let t = enc(text); let n = t.len(); self.s.edit = Edit { id: k, text: t, caret: n, anchor: 0, dx: 0.0, blink: Some(self.now), touched: false }; }
        if !focused && self.s.edit.id == k { out.left = true; self.s.edit = Edit::default(); }
        if focused && self.s.edit.text != enc(text) && !self.s.edit.touched { let t = enc(text); let n = t.len(); let e = &mut self.s.edit; e.text = t; e.caret = e.caret.min(n); e.anchor = e.anchor.min(n); }
        self.s.edit.touched = false;
        // mouse
        let hover = self.hover(r.inset(-4.0));
        if hover { self.s.cursor = Cursor::Text; }
        if hover && self.i.pressed {
            self.i.pressed = false;
            self.s.active = k;
            if self.s.focus != k { self.s.focus = k; self.busy = true; } // starts with everything selected
            else {
                let x = self.i.mouse.0 - r.x + self.s.edit.dx;
                let at = self.g.caret_at(text, style, x);
                let all = self.i.double;
                let n = self.s.edit.text.len();
                let e = &mut self.s.edit;
                if all { (e.anchor, e.caret) = (0, n); } else { e.caret = at; if !self.i.shift { e.anchor = at; } }
                e.blink = Some(self.now);
            }
        } else if self.s.active == k && focused && self.i.down && !self.i.double {
            let x = self.i.mouse.0 - r.x + self.s.edit.dx;
            let at = self.g.caret_at(text, style, x);
            if self.s.edit.id == k && self.s.edit.caret != at { self.s.edit.caret = at; }
        }
        if self.s.active == k && self.i.released { self.s.active = 0; }
        if focused {
            let (keys, chars) = (std::mem::take(&mut self.i.keys), std::mem::take(&mut self.i.chars));
            let (ctrl, shift) = (self.i.ctrl, self.i.shift);
            let e = &mut self.s.edit;
            let before = e.text.clone();
            let put = |e: &mut Edit, new: &[u16]| { let (a, b) = (e.caret.min(e.anchor), e.caret.max(e.anchor)); e.text.splice(a..b, new.iter().copied()); e.caret = a + new.len(); e.anchor = e.caret; };
            let step = |t: &[u16], at: usize, fwd: bool, word: bool| -> usize {
                let (mut i, n) = (at as isize, t.len() as isize);
                let d = if fwd { 1 } else { -1 };
                loop {
                    i += d;
                    if i <= 0 || i >= n { return i.clamp(0, n) as usize; }
                    if (0xdc00..0xe000).contains(&t[i as usize]) { continue; } // middle of a pair
                    if !word || (t[i as usize - 1] == 32) != (t[i as usize] == 32) && (t[i as usize - 1] == 32) { return i as usize; }
                }
            };
            for key in keys {
                let mut moved = None;
                match key {
                    vk::LEFT => moved = Some(if !shift && e.caret != e.anchor { e.caret.min(e.anchor) } else { step(&e.text, e.caret, false, ctrl) }),
                    vk::RIGHT => moved = Some(if !shift && e.caret != e.anchor { e.caret.max(e.anchor) } else { step(&e.text, e.caret, true, ctrl) }),
                    vk::HOME => moved = Some(0),
                    vk::END => moved = Some(e.text.len()),
                    vk::BACK => { if e.caret == e.anchor { e.anchor = step(&e.text, e.caret, false, ctrl); } put(e, &[]); }
                    vk::DEL => { if e.caret == e.anchor { e.anchor = step(&e.text, e.caret, true, ctrl); } put(e, &[]); }
                    vk::ENTER => out.enter = true,
                    vk::ESC => out.esc = true,
                    vk::UP => out.up += 1,
                    vk::DOWN => out.up -= 1,
                    0x41 if ctrl => (e.anchor, e.caret) = (0, e.text.len()),
                    0x43 | 0x58 if ctrl => { let (a, b) = (e.caret.min(e.anchor), e.caret.max(e.anchor)); if a < b { crate::win::set_clipboard(&e.text[a..b]); if key == 0x58 { put(e, &[]); } } }
                    0x56 if ctrl => { let c: Vec<u16> = crate::win::clipboard().into_iter().filter(|c| *c >= 32).collect(); put(e, &c); }
                    _ => {}
                }
                if let Some(m) = moved { e.caret = m; if !shift { e.anchor = m; } }
                e.blink = Some(self.now);
            }
            if !chars.is_empty() { put(e, &chars); e.blink = Some(self.now); }
            if e.text != before { *text = String::from_utf16_lossy(&e.text); e.touched = true; out.changed = true; }
        }
        // drawing
        let old = self.view;
        self.view = old.intersect(r.inset(-1.0));
        self.g.clip(self.view);
        if text.is_empty() { self.g.text(hint, r, style.color(self.th.faint)); }
        if focused && self.s.edit.id == k {
            let (caret, anchor) = (self.s.edit.caret, self.s.edit.anchor);
            let (cx, ax) = (self.g.caret_x(text, style, caret), self.g.caret_x(text, style, anchor));
            let e = &mut self.s.edit;
            e.dx = e.dx.clamp((cx - r.w + 2.0).max(0.0), cx);
            let x0 = r.x - e.dx;
            let half = self.g.height("Ậg", style, 999.0) / 2.0;
            let lit = (self.now - e.blink.unwrap_or(self.now)).as_millis() / 530 % 2 == 0;
            if cx != ax { self.g.fill(rect(x0 + cx.min(ax), r.cy() - half, (cx - ax).abs(), 2.0 * half), if self.mc() { 0x3a5fcdff } else { alpha(self.th.accent, 0.35) }); }
            self.g.text(text, rect(x0, r.y, 9999.0, r.h), style);
            if lit { self.g.fill(rect((x0 + cx).round(), r.cy() - half + 1.0, self.m(1.5, 2.0), 2.0 * half - 2.0), style.color); }
            self.s.caret = Some((x0 + cx, r.cy() + half));
            self.wake = self.wake.min(0.53);
        } else { self.g.text(text, r, style); }
        self.g.unclip();
        self.view = old;
        out
    }
    pub fn field_frame(&mut self, r: Rect, focused: bool) {
        if self.mc() { self.g.fill(r, if focused { 0xffffffff } else { 0xa0a0a0ff }); self.g.fill(r.inset(2.0), 0x000000ff); }
        else {
            let rad = if self.th.glass() { 99.0 } else { 8.0 };
            if focused { self.g.round(r.inset(-3.0), rad + 3.0, alpha(self.th.accent, 0.22)); }
            self.g.round(r, rad, if self.th.glass() { 0xffffff17 } else { self.th.panel });
            self.g.stroke(r, rad, 1.0, if focused { self.th.accent } else { self.th.edge });
        }
    }
    pub fn field_text(&self) -> Text { Text::new(14.0, if self.mc() { 0xffffffff } else { self.th.ink }) }
    pub fn input(&mut self, k: impl Hash, r: Rect, text: &mut String, hint: &str) -> Typed {
        let k = id(k);
        let f = self.enabled && self.s.focus == k;
        self.field_frame(r, f);
        let t = self.field_text();
        self.edit(k, rect(r.x + 10.0, r.y, r.w - 20.0, r.h), text, hint, t)
    }
    /// True in the first frame that `k` is drawn after a pause.
    pub fn opened(&mut self, k: impl Hash) -> bool {
        let f = self.s.frame;
        let s = self.s.springs.entry(id(k) ^ 0x99).or_insert(Spring { x: 0.0, v: 0.0, seen: 0 });
        let new = f.wrapping_sub(s.seen) > 1;
        s.seen = f;
        new
    }
    pub fn focus(&mut self, k: impl Hash) { self.s.focus = id(k); }
    pub fn unfocus(&mut self) { self.s.focus = 0; }
    pub fn is_focus(&self, k: Id) -> bool { self.s.focus == k }

    /// Search box: a round button that expands while used and folds back when empty.
    pub fn search(&mut self, k: &str, x: f32, y: f32, h: f32, full: f32, text: &mut String, hint: &str) -> f32 {
        let i = id(k);
        let folds = self.anim && !self.mc();
        let open = !folds || self.s.focus == i || !text.is_empty();
        let w = self.spring(i ^ 5, if open { full } else { h }, true).max(h);
        let r = rect(x, y, w, h);
        let f = self.enabled && self.s.focus == i;
        self.field_frame(r, f);
        let hot = self.hover(r) && !open;
        let s = self.spring(i ^ 6, if hot { 1.0 } else { 0.0 }, true);
        self.icon_turned("search", rect(r.x + h / 2.0 - 8.0, r.cy() - 8.0, 16.0, 16.0).scaled(1.0 + 0.18 * s, 1.0 + 0.18 * s), if self.mc() { 0xffffffff } else { self.th.muted }, -12.0 * s);
        if !open { if self.press(i, r).clicked { self.s.focus = i; self.busy = true; } self.tip(r, hint); return w; }
        if !text.is_empty() {
            let c = rect(r.right() - h, r.y, h, h);
            let p = self.press(i ^ 7, c);
            self.icon("close", rect(c.cx() - 7.0, c.cy() - 7.0, 14.0, 14.0), if self.mc() { 0xffffffff } else if p.hover { self.th.ink } else { self.th.muted });
            if p.clicked { text.clear(); self.s.focus = i; self.s.edit.id = 0; }
        }
        let t = self.field_text();
        let e = self.edit(i, rect(r.x + h - 2.0, r.y, (r.w - 2.0 * h + 6.0).max(0.0), r.h), text, hint, t);
        if e.esc { if text.is_empty() { self.s.focus = 0; } text.clear(); self.s.edit.id = 0; }
        w
    }

    // ---------- drop-down ----------
    pub fn dropdown(&mut self, k: impl Hash, r: Rect, items: &[String], sel: usize) -> Option<usize> {
        let k = id(k);
        let label = items.get(sel).cloned().unwrap_or_default();
        let open = self.s.popup.as_ref().is_some_and(|p| p.id == k);
        if self.button_as(k, r, "", &label, Btn::Plain, Align::Left) { self.s.popup = Some(Popup { id: k, at: r, items: items.to_vec(), sel }); self.busy = true; }
        let turn = self.spring(k ^ 4, if open { -90.0 } else { 90.0 }, true);
        self.icon_turned("chevron", rect(r.right() - 24.0, r.cy() - 7.0, 14.0, 14.0), if self.mc() { 0xffffffff } else { self.th.muted }, turn);
        match self.s.picked { Some((i, n)) if i == k => { self.s.picked = None; Some(n) } _ => None }
    }

    // ---------- scrolling ----------
    /// Wheel, scrollbar and smooth movement. Returns the offset to draw at.
    pub fn scroll(&mut self, k: impl Hash, view: Rect, content: f32, top: f32) -> f32 {
        let k = id(k);
        let over = self.hover(view);
        let mut s = self.s.scrolls.get(&k).copied().unwrap_or_default();
        s.max = (content - view.h).max(0.0);
        if over && self.i.wheel != 0.0 { s.to -= self.i.wheel * 100.0; self.i.wheel = 0.0; }
        // scrollbar
        let track = rect(view.right() - 10.0, view.y + top + 4.0, 8.0, view.h - top - 8.0);
        if s.max > 0.0 {
            let len = (track.h * view.h / content).max(30.0);
            let y = track.y + (track.h - len) * (s.pos / s.max);
            let knob = rect(track.x, y, track.w, len);
            if self.hover(track.inset(-3.0)) && self.i.pressed { self.i.pressed = false; self.s.active = k; s.grab = Some(if knob.has((track.cx(), self.i.mouse.1)) { self.i.mouse.1 - y } else { len / 2.0 }); }
            if let (Some(g), true) = (s.grab, self.i.down) { s.to = (self.i.mouse.1 - g - track.y) / (track.h - len).max(1.0) * s.max; s.pos = s.to.clamp(0.0, s.max); }
            let hot = s.grab.is_some() || self.hover(track.inset(-3.0));
            let wide = self.spring(k ^ 2, if hot { 1.0 } else { 0.0 }, false);
            let kw = 4.0 + 4.0 * wide;
            self.g.round(rect(track.right() - kw, y, kw, len), 4.0, if hot { self.th.muted } else { self.th.edge });
        }
        if self.i.released && s.grab.is_some() { s.grab = None; self.s.active = 0; }
        s.to = s.to.clamp(0.0, s.max);
        if self.anim { let d = s.to - s.pos; if d.abs() < 0.5 { s.pos = s.to; } else { s.pos += d * (1.0 - (-self.dt * 17.0).exp()); self.busy = true; } } else { s.pos = s.to; }
        s.pos = s.pos.clamp(0.0, s.max);
        self.s.scrolls.insert(k, s);
        if self.mc() { s.pos.round() } else { (s.pos * self.surf.scale).round() / self.surf.scale }
    }
    /// How tall a scrolled page turned out in the last frame.
    pub fn content_height(&self, k: Id) -> f32 { self.s.content.get(&k).copied().unwrap_or(1e5) }
    pub fn set_content_height(&mut self, k: Id, h: f32) { if self.s.content.insert(k, h).is_none_or(|o| (o - h).abs() > 0.5) { self.busy = true; } }
    pub fn scroll_to(&mut self, k: impl Hash, y: f32) { if let Some(s) = self.s.scrolls.get_mut(&id(k)) { s.to = y.clamp(0.0, s.max); self.busy = true; } }
    pub fn scroll_reset(&mut self, k: impl Hash) { self.s.scrolls.remove(&id(k)); }
    /// Keep a row that got the keyboard focus in sight.
    pub fn scroll_show(&mut self, k: impl Hash, top: f32, bottom: f32, h: f32) { if let Some(s) = self.s.scrolls.get_mut(&id(k)) { if top < s.to { s.to = top.max(0.0); } else if bottom > s.to + h { s.to = (bottom - h).min(s.max); } self.busy = true; } }

    // ---------- on top of everything ----------
    pub fn finish(&mut self) {
        self.enabled = true;
        self.masks.clear();
        self.view = rect(0.0, 0.0, self.w, self.h);
        if let Some(p) = self.s.popup.take() { if let Some(p) = self.draw_popup(p) { self.s.popup = Some(p); } }
        if let Some((k, b)) = self.s.note.take() { let v = self.spring_from(k ^ 8, 0.7, 1.0, true); self.bubble(&b, v, 290.0); self.s.note = Some((k, b)); if self.key(vk::ESC) { self.s.note = None; } }
        else if let Some(b) = self.tip.take() { self.bubble(&b, 1.0, 320.0); }
        if self.i.released { self.s.active = 0; }
        if self.i.pressed { self.s.focus = 0; } // clicked on nothing
    }
    fn draw_popup(&mut self, p: Popup) -> Option<Popup> {
        let ih = self.m(32.0, 34.0);
        let shown = p.items.len().min(((self.h - 40.0) / ih) as usize).min(11);
        let w = p.items.iter().map(|t| self.g.measure(t, Text::new(13.0, 0).bold())).fold(p.at.w, |a, b| a.max(b + 46.0)).min(self.w - 16.0);
        let h = shown as f32 * ih + 10.0;
        let below = p.at.bottom() + h + 6.0 < self.h;
        let r = rect(p.at.x.min(self.w - w - 8.0), if below { p.at.bottom() + 5.0 } else { (p.at.y - h - 5.0).max(8.0) }, w, h);
        let v = self.spring_from(p.id ^ 11, 0.86, 1.0, true);
        self.floating(r.scaled(1.0, v), 10.0);
        let view = r.inset(5.0);
        let content = p.items.len() as f32 * ih;
        if self.s.springs.get(&(p.id ^ 11)).is_some_and(|s| s.x < 0.87) || !self.s.scrolls.contains_key(&id(("popup", p.id))) { self.scroll_reset(("popup", p.id)); }
        let y0 = self.scroll(("popup", p.id), view, content, 0.0);
        let (mut keep, mut hit) = (true, None);
        self.clip(view, |ui| for (n, t) in p.items.iter().enumerate() {
            let c = rect(view.x, view.y + n as f32 * ih - y0, view.w, ih);
            if !ui.seen(c) { continue; }
            let a = ui.press(p.id ^ id(("i", n)), c);
            if a.hover || a.focus { ui.g.round(c, 7.0, if ui.mc() { ui.th.accent_soft } else { ui.th.panel2 }); }
            ui.g.text(t, rect(c.x + 10.0, c.y, c.w - 34.0, c.h), Text::new(13.0, if n == p.sel { ui.th.accent_ink } else { ui.th.ink }).bold());
            if n == p.sel { ui.icon("check", rect(c.right() - 24.0, c.cy() - 7.0, 14.0, 14.0), ui.th.accent_ink); }
            if a.clicked { hit = Some(n); }
        });
        if let Some(n) = hit { self.s.picked = Some((p.id, n)); self.busy = true; keep = false; }
        if self.key(vk::ESC) || (self.i.pressed && !r.has(self.i.mouse)) { keep = false; self.i.pressed = false; self.busy = true; }
        if !keep { self.s.scrolls.remove(&id(("popup", p.id))); }
        keep.then_some(p)
    }
    fn bubble(&mut self, b: &Bubble, grow: f32, max: f32) {
        let t = Text::new(13.0, self.th.toast_ink).wrap();
        let max = max.min(self.w - 24.0) * self.m(1.0, 1.25);
        let w = self.g.measure(&b.text, t).min(max - 24.0) + 2.0;
        let h = self.g.height(&b.text, t, w);
        let (bw, bh) = (w + 24.0, h + 16.0);
        let above = b.at.y - bh - 9.0 > 4.0;
        let x = (b.at.cx() - bw / 2.0).clamp(8.0, (self.w - bw - 8.0).max(8.0));
        let r = rect(x, if above { b.at.y - bh - 9.0 } else { b.at.bottom() + 9.0 }, bw, bh);
        let (mc, bg) = (self.mc(), self.th.toast);
        self.g.shadow(r, 8.0, 0.6);
        self.g.layer(((grow - 0.7) / 0.3).clamp(0.0, 1.0), (grow, grow), (b.at.cx(), b.at.cy()), |g| {
            if mc { g.fill(r, 0x100010f4); g.stroke(r.inset(2.0), 0.0, 2.0, 0x2d0a63ff); } else { g.round(r, 9.0, alpha(bg, 1.0)); }
            g.text(&b.text, rect(r.x + 12.0, r.y, w, r.h), t);
        });
    }
    /// Input is blocked while a drop-down is open (it handles its own).
    pub fn begin_content(&mut self, modal: bool) { self.enabled = !modal && self.s.popup.is_none(); }
}
