//! The main window: sidebar, the four tabs and everything floating above them.
mod dialogs;
mod list;
mod maps;
pub mod mini;
mod plan;
mod settings;

use crate::{core::*, gfx::*, i18n::t, model::*, store::*, ui::*};
use std::{collections::{HashMap, HashSet}, path::PathBuf, rc::Rc, time::Instant};
pub use dialogs::Dialog;

/// What only the window code can do.
pub enum Cmd { PickList, PickFolder, ExportBackup, PickBackup, OpenData, OpenMini, ShowMain, OnTop(bool), Recover }
/// Changes asked for while drawing; run right after, when nothing borrows the data any more.
pub type Acts = Vec<Box<dyn FnOnce(&mut Store, &mut Screen)>>;

pub struct Cache { rev: u64, search: String, pub project: Rc<Project>, pub map: Option<Rc<GameMap>>, pub view: Rc<View> }
#[derive(Default)]
pub struct Screen {
    pub dialog: Option<Dialog>,
    menu: bool,
    cache: Option<Cache>,
    plans: Option<(u64, String, Rc<Vec<Plan>>)>,
    anchor: Option<String>,             // last ticked row, for Shift
    draft: Option<(Id, String, String)>, // number being typed: (field, item, text)
    note_draft: Option<(Id, String, String, String)>, // farm note being typed: (field, map, farm, text)
    focus_next: Option<Id>,
    leaving: HashMap<String, Instant>,  // finished rows sliding away
    jump: Option<String>,
    farm_query: String,
    farm_show: usize,
    plan_open: HashSet<String>,
    message: Option<String>,
    dirs: Option<Vec<PathBuf>>,
}

impl Screen {
    pub fn picked_list(&mut self, st: &mut Store, list: Option<(String, Vec<(String, u64)>)>, archived: Option<String>) {
        match list {
            Some((schematic, rows)) => {
                let map = st.current().map(|p| p.map_id.clone()).and_then(|m| st.maps.iter().position(|x| x.id == m)).unwrap_or(0);
                self.dialog = Some(Dialog::Import { name: schematic.clone(), schematic, rows, map, new_map: String::new(), archived });
            }
            None => st.error = Some((t(st.lang(), "parseError").into(), Instant::now())),
        }
    }
    pub fn backup_done(&mut self, err: Option<String>) { self.message = Some(err.unwrap_or_else(|| "✔".into())); }
    pub fn picked_backup(&mut self, text: String) { self.dialog = Some(Dialog::confirm("importBackupQ", "importBackup", dialogs::Do::ImportBackup(text))); }
    /// Finish what is half done: typed numbers, rows on their way out.
    pub fn leave(&mut self, st: &mut Store) {
        self.commit(st);
        for (k, _) in std::mem::take(&mut self.leaving) { if st.current().is_some_and(|p| p.items.iter().any(|i| i.key == k && i.status != Status::Done)) { st.toggle_done(&k); } }
    }
    fn commit(&mut self, st: &mut Store) {
        if let Some((_, key, text)) = self.draft.take() { if let Ok(n) = text.replace(' ', "").parse::<u64>() { st.set_collected(&key, n); } }
        if let Some((_, map, farm, text)) = self.note_draft.take() { st.set_note(&map, true, &farm, &text); }
    }
    /// The open build with its grouped view, rebuilt only when something changed.
    fn view(&mut self, st: &Store) -> Option<&Cache> {
        if self.cache.as_ref().is_none_or(|c| c.rev != st.rev || c.search != st.search) {
            self.cache = st.current().map(|p| {
                let map = st.map_of(p);
                Cache { rev: st.rev, search: st.search.clone(), view: Rc::new(build_view(&st.db, p, map, &st.set, &st.search)), map: map.map(|m| Rc::new(m.clone())), project: Rc::new(p.clone()) }
            });
        }
        self.cache.as_ref()
    }
    fn plan(&mut self, st: &Store, map: &GameMap) -> Rc<Vec<Plan>> {
        if self.plans.as_ref().is_none_or(|p| p.0 != st.rev || p.1 != map.id) { self.plans = Some((st.rev, map.id.clone(), Rc::new(farm_plan(&st.db, st.projects.iter(), map)))); }
        self.plans.as_ref().unwrap().2.clone()
    }
}

pub fn draw(ui: &mut Ui, st: &mut Store, sc: &mut Screen, cmds: &mut Vec<Cmd>) {
    let mut acts: Acts = vec![];
    // a field that lost the focus keeps what was typed
    if sc.draft.as_ref().is_some_and(|d| !ui.is_focus(d.0)) || sc.note_draft.as_ref().is_some_and(|d| !ui.is_focus(d.0)) { sc.commit(st); }
    if let Some(f) = sc.focus_next.take() { ui.s.focus = f; }
    if st.undo.as_ref().is_some_and(|u| u.at.elapsed().as_secs() >= UNDO_SECS) { st.undo = None; }
    if st.error.as_ref().is_some_and(|e| e.1.elapsed().as_secs() >= 6) && !st.unsaved() { st.error = None; }
    let modal = sc.dialog.is_some() || sc.menu;
    ui.begin_content(modal);
    if ui.enabled && ui.i.ctrl && !ui.typing() && ui.key(0x5a) { st.run_undo(); }

    ui.background();
    let toast = undo_rect(ui, st);
    ui.masks.extend(toast);
    let bulk = bulk_rect(ui, st);
    ui.masks.extend(bulk);
    let main = sidebar(ui, st, &mut acts, cmds);
    match st.tab {
        Tab::List => list::draw(ui, st, sc, main, &mut acts, cmds),
        Tab::Plan => plan::draw(ui, st, sc, main, &mut acts),
        Tab::Maps => maps::draw(ui, st, sc, main, &mut acts),
        Tab::Settings => settings::draw(ui, st, sc, main, &mut acts, cmds),
    }
    ui.masks.clear();
    if let Some(r) = bulk { bulk_bar(ui, st, r, &mut acts); }
    if let Some(r) = toast { undo_toast(ui, st, r, &mut acts); }
    if let Some((e, _)) = &st.error {
        let w = ui.g.measure(e, Text::new(13.0, 0).bold()).min(ui.w * 0.7) + 28.0;
        let r = rect(ui.w - w - 16.0, ui.h - 56.0, w, 40.0);
        ui.g.round(r, 10.0, ui.th.danger);
        ui.g.text(e, r.inset(12.0), Text::new(13.0, 0xffffffff).bold());
        ui.wake = ui.wake.min(1.0);
    }
    if sc.menu { ui.begin_content(false); list::menu(ui, st, sc, main, &mut acts); }
    if sc.dialog.is_some() { ui.begin_content(false); dialogs::draw(ui, st, sc, &mut acts); }
    for a in acts { a(st, sc); }
}

pub fn side_width(ui: &Ui) -> f32 { let narrow = ui.w < 1200.0; if ui.mc() { if narrow { 236.0 } else { 280.0 } } else if narrow { 210.0 } else { 250.0 } }

fn sidebar(ui: &mut Ui, st: &Store, acts: &mut Acts, cmds: &mut Vec<Cmd>) -> Rect {
    let (th, lang, w) = (ui.th, st.lang(), side_width(ui));
    let r = if th.glass() { rect(10.0, 10.0, w - 10.0, ui.h - 20.0) } else { rect(0.0, 0.0, w, ui.h) };
    if th.glass() { ui.panel(r, 13.0); } else if th.mc() { ui.g.fill(r, 0x000000ff); let i = rect(r.x, r.y, r.w - 2.0, r.h); ui.g.fill(i, th.side); ui.bevel(i); } else { ui.g.fill(r, th.side); ui.g.fill(rect(r.right() - 1.0, 0.0, 1.0, r.h), th.line); }
    let (x, w) = (r.x + 12.0, r.w - 24.0);
    let mut y = r.y + 14.0;
    ui.g.image("logo", rect(x + 4.0, y, 40.0, 40.0), 1.0, true);
    ui.g.text("MTR Check list", rect(x + 52.0, y, w - 52.0, 22.0), Text::new(if ui.mc() { 16.0 } else if ui.w < 1200.0 { 15.0 } else { 16.5 }, th.ink).bold());
    splash(ui, rect(x + 52.0, y + 21.0, w - 52.0, 19.0), t(lang, "appSub"));
    y += 52.0;
    let tabs = [(Tab::List, "tabMaterials", "materials"), (Tab::Plan, "tabPlan", "plan"), (Tab::Maps, "tabMaps", "maps"), (Tab::Settings, "tabSettings", "settings")];
    let (h, gap) = (ui.m(35.0, 36.0), ui.m(2.0, 3.0));
    let sel = tabs.iter().position(|x| x.0 == st.tab).unwrap();
    if !th.mc() {
        let p = ui.glide(id("tabs"), rect(x, y + sel as f32 * (h + gap), w, h), false);
        ui.g.round(p, if th.glass() { 99.0 } else { 8.0 }, if th.glass() { 0xffffff2b } else { th.accent_soft });
        if th.glass() { ui.shine(p, p.h / 2.0); }
    }
    for (n, (tab, key, icon)) in tabs.into_iter().enumerate() {
        let c = rect(x, y, w, h);
        y += h + gap;
        if ui.mc() { if ui.button_as(id(("tab", n)), c, icon, t(lang, key), if n == sel { Btn::On } else { Btn::Plain }, Align::Left) { acts.push(Box::new(move |s, _| s.set_tab(tab))); } continue; }
        let p = ui.press(id(("tab", n)), c);
        let k = ui.spring(id(("tab-i", n)), if p.hover { 1.0 } else { 0.0 }, true);
        let fg = if n == sel { th.accent_ink } else if p.hover { th.ink } else { th.muted };
        if p.hover && n != sel { ui.g.round(c, if th.glass() { 99.0 } else { 8.0 }, alpha(th.panel2, k.min(1.0))); }
        ui.icon_turned(icon, rect(c.x + 12.0, c.cy() - 9.0, 18.0, 18.0).scaled(1.0 + 0.14 * k, 1.0 + 0.14 * k), fg, -6.0 * k);
        ui.g.text(t(lang, key), rect(c.x + 39.0, c.y, c.w - 46.0, c.h), Text::new(14.0, fg).bold());
        if p.focus { ui.g.stroke(c, 8.0, 2.0, th.accent); }
        if p.clicked { acts.push(Box::new(move |s, _| s.set_tab(tab))); }
    }
    y += 14.0;
    ui.g.text(t(lang, "builds"), rect(x + 4.0, y, w, 22.0), Text::new(14.0, th.ink).bold());
    let nx = x + 10.0 + ui.g.measure(t(lang, "builds"), Text::new(14.0, 0).bold());
    ui.note(nx, y + 11.0, t(lang, "noteBuilds"));
    y += 30.0;
    if ui.button("pick", rect(x, y, w, ui.m(34.0, 36.0)), "pick", t(lang, "pickFile"), Btn::Plain) { cmds.push(Cmd::PickList); }
    y += ui.m(46.0, 48.0);
    // builds, per map, newest change first
    let view = rect(r.x + 4.0, y, r.w - 8.0, r.bottom() - y - 8.0);
    let row = ui.m(74.0, 92.0);
    let maps: Vec<(&GameMap, Vec<&Project>)> = st.maps.iter().map(|m| (m, st.projects.iter().filter(|p| p.map_id == m.id).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect();
    let content: f32 = maps.iter().map(|m| 28.0 + m.1.len() as f32 * (row + 6.0)).sum();
    let off = ui.scroll("builds", view, content, 0.0);
    ui.clip(view, |ui| {
        let mut y = view.y - off;
        for (m, mut ps) in maps {
            ui.g.text(&m.name, rect(x + 4.0, y, w - 8.0, 22.0), Text::new(12.0, th.muted).bold());
            y += 28.0;
            ps.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
            for p in ps {
                let c = rect(x, y, w, row);
                y += row + 6.0;
                if !ui.seen(c) { continue; }
                let on = st.tab == Tab::List && st.set.current_project.as_ref() == Some(&p.id);
                let a = ui.press(id(("build", &p.id)), c);
                let v = ui.spring(id(("build-h", &p.id)), if a.held { -1.0 } else if a.hover { 1.0 } else { 0.0 }, true);
                let c = if ui.mc() { c } else { c.shift(0.0, -1.5 * v.max(0.0)) };
                let (mut fg, mut sub, mut sh) = (if on { th.accent_ink } else { th.ink }, th.muted, 0);
                if ui.mc() { ui.g.nine(if on || a.hover { "ui/mc/button_highlighted" } else { "ui/mc/button" }, c, 3.0, 6.0); (fg, sub, sh) = (if on || a.hover { 0xffffa0ff } else { 0xffffffff }, 0xdcdcdcff, 0x3f3f3fff); }
                else if th.glass() { ui.g.round(c, 16.0, if on { 0xffffff1f } else { alpha(0xffffffff, 0.04 + 0.05 * v.max(0.0)) }); if on { ui.g.stroke(c, 16.0, 1.0, 0xffffff24); ui.shine(c, 16.0); } }
                else { ui.g.round(c, 8.0, if on { th.accent_soft } else { alpha(th.panel2, v.clamp(0.0, 1.0)) }); }
                if a.focus { ui.g.stroke(c, 8.0, 2.0, th.accent); }
                let i = rect(c.x + 12.0, c.y + 7.0, c.w - 24.0, c.h - 14.0);
                let q = ratio(project_qty(p));
                marquee(ui, &p.name, rect(i.x, i.y, i.w, ui.m(22.0, 26.0)), Text::new(13.5, fg).bold().shadow(sh), a.hover);
                ui.g.text(&format!("{} {} · {}", p.items.len(), t(lang, "types"), pct(q)), rect(i.x, i.y + ui.m(23.0, 27.0), i.w, 18.0), Text::new(12.0, sub).shadow(sh));
                ui.bar(("build-bar", &p.id), rect(i.x, i.bottom() - ui.m(9.0, 13.0), i.w, ui.m(6.0, 12.0)), q);
                if !ui.mc() { ui.tip(c, &p.name); }
                if a.clicked { let k = p.id.clone(); acts.push(Box::new(move |s, sc| { sc.leave(s); s.select_project(&k); })); }
            }
        }
    });
    let side = side_width(ui);
    rect(side, 0.0, ui.w - side, ui.h)
}

/// "by NguyenFinn"; in the Minecraft themes it is the yellow text of the title screen, pulsing for 4 s and while pointed at.
fn splash(ui: &mut Ui, r: Rect, text: &str) {
    if !ui.mc() { return ui.g.text(text, r, Text::new(12.0, ui.th.muted).bold()); }
    let k = id("splash");
    if ui.hover(r.inset(-8.0)) { ui.kick(k ^ 1, 0.0); }
    let since = ui.since_change(k, 1).unwrap_or(60.0);
    let go = ui.anim && (since < 4.0 || ui.hover(r.inset(-8.0)));
    let wave = if go { ui.busy = true; (since * std::f32::consts::TAU).sin().abs() * 0.07 } else { 0.0 };
    ui.g.layer(1.0, (1.0 + wave, 1.0 + wave), (r.x + 50.0, r.cy()), |g| g.text(text, r, Text::new(16.0, 0xffff00ff).shadow(0x3f3f00ff)));
}
/// Label that is too long for its button: Minecraft scrolls it to the end and back.
fn marquee(ui: &mut Ui, text: &str, r: Rect, s: Text, run: bool) {
    let over = ui.g.measure(text, s) - r.w;
    if !(ui.mc() && run && over > 0.0 && ui.anim) { return ui.g.text(text, r, s); }
    let t = clock() / 5.0 * std::f32::consts::PI;
    ui.busy = true;
    ui.clip(r, |ui| ui.g.text(text, rect((r.x - over * (0.5 - 0.5 * t.cos())).round(), r.y, r.w + over + 2.0, r.h), s));
}
fn clock() -> f32 { thread_local!(static T: Instant = Instant::now()); T.with(|t| t.elapsed().as_secs_f32()) }

// ---------- bottom bars ----------
fn undo_rect(ui: &mut Ui, st: &Store) -> Option<Rect> {
    let u = st.undo.as_ref()?;
    let b = ui.btn_width("", t(st.lang(), "undo"));
    let w = ui.g.measure(&u.text, Text::new(13.0, 0).bold()) + b + ui.m(40.0, 48.0);
    let age = u.at.elapsed().as_secs_f32();
    let life = UNDO_SECS as f32;
    if ui.mc() {
        // like an advancement: in from the top right corner and out again
        let v = if !ui.anim { 1.0 } else { (age / 0.6).min(1.0).min((life - age) / 0.6).max(0.0) };
        let e = 1.0 - (1.0 - v).powi(3);
        if v < 1.0 { ui.busy = true; }
        ui.wake = ui.wake.min((life - 0.6 - age).max(0.02));
        return Some(rect((ui.w - w * e).round(), 0.0, w, 64.0));
    }
    let v = ui.spring_from(id("undo-rise"), 0.0, 1.0, true);
    ui.wake = ui.wake.min((life - age).max(0.02));
    let lift = if st.selected.is_empty() { 0.0 } else { 62.0 };
    Some(rect((ui.w - w) / 2.0, ui.h - 62.0 - lift + (1.0 - v) * 70.0, w, 44.0))
}
fn undo_toast(ui: &mut Ui, st: &Store, r: Rect, acts: &mut Acts) {
    let Some(u) = &st.undo else { return };
    let label = t(st.lang(), "undo");
    let bw = ui.btn_width("", label);
    if ui.mc() {
        if !ui.g.nine("ui/mc/toast", r, 4.0, 8.0) { ui.g.fill(r, 0x212121ff); }
        ui.g.text(&u.text, rect(r.x + 18.0, r.y, r.w - bw - 40.0, r.h), Text::new(16.0, 0xffffffff));
        if ui.button("undo", rect(r.right() - bw - 14.0, r.cy() - 18.0, bw, 36.0), "", label, Btn::Plain) { acts.push(Box::new(|s, _| s.run_undo())); }
    } else {
        let rad = if ui.th.glass() { 99.0 } else { 10.0 };
        ui.g.shadow(r, 10.0, 0.7);
        ui.g.round(r, rad, ui.th.toast);
        let ink = ui.th.toast_ink;
        ui.g.text(&u.text, rect(r.x + 16.0, r.y, r.w - bw - 34.0, r.h), Text::new(13.0, ink).bold());
        let b = rect(r.right() - bw - 7.0, r.y + 7.0, bw, r.h - 14.0);
        let p = ui.press(id("undo"), b);
        let v = ui.spring(id("undo-b"), if p.held { 1.0 } else { 0.0 }, true);
        ui.g.round(b.scaled(1.0 - 0.07 * v, 1.0 - 0.1 * v), if ui.th.glass() { 99.0 } else { 6.0 }, alpha(ink, if p.hover { 0.28 } else { 0.15 }));
        ui.g.text(label, b, Text::new(13.0, ink).bold().center());
        if p.clicked { acts.push(Box::new(|s, _| s.run_undo())); }
    }
}
const BULK: [Status; 3] = [Status::None, Status::Collecting, Status::Done];
fn bulk_rect(ui: &mut Ui, st: &Store) -> Option<Rect> {
    if st.selected.is_empty() || st.tab != Tab::List { return None; }
    let mut w = 34.0 + ui.g.measure(&format!("{} {}", st.selected.len(), t(st.lang(), "selectedN")), Text::new(14.0, 0).bold());
    for s in BULK { w += ui.btn_width("", t(st.lang(), status_key(s))) + 8.0; }
    w += ui.btn_width("", t(st.lang(), "clearSelection")) + 8.0;
    let v = ui.spring_from(id("bulk-rise"), 0.0, 1.0, true);
    Some(rect((ui.w - w) / 2.0, ui.h - 68.0 + (1.0 - v) * 80.0, w, 52.0))
}
fn bulk_bar(ui: &mut Ui, st: &Store, r: Rect, acts: &mut Acts) {
    let lang = st.lang();
    ui.floating(r, if ui.th.glass() { 26.0 } else { 10.0 });
    let text = format!("{} {}", st.selected.len(), t(lang, "selectedN"));
    let s = Text::new(14.0, ui.th.ink).bold();
    let mut x = r.x + 18.0;
    let tw = ui.g.measure(&text, s);
    ui.g.text(&text, rect(x, r.y, tw + 2.0, r.h), s);
    x += tw + 14.0;
    for st_ in BULK {
        let w = ui.btn_width("", t(lang, status_key(st_)));
        if ui.button(("bulk", st_), rect(x, r.y + 9.0, w, r.h - 18.0), "", t(lang, status_key(st_)), Btn::Plain) { acts.push(Box::new(move |s, _| { let k = std::mem::take(&mut s.selected); s.set_status(&k, st_); })); }
        x += w + 8.0;
    }
    let w = ui.btn_width("", t(lang, "clearSelection"));
    if ui.button("bulk-clear", rect(x, r.y + 9.0, w, r.h - 18.0), "", t(lang, "clearSelection"), Btn::Link) || ui.key(vk::ESC) { acts.push(Box::new(|s, _| { s.selected.clear(); s.rev += 1; })); }
}

// ---------- shared pieces ----------
/// Lays boxes out left to right and wraps; `y` ends below the last line.
pub struct Flow { x0: f32, right: f32, pub x: f32, pub y: f32, line: f32, gap: f32 }
impl Flow {
    pub fn new(x: f32, y: f32, w: f32, line: f32, gap: f32) -> Flow { Flow { x0: x, right: x + w, x, y, line, gap } }
    pub fn next(&mut self, w: f32) -> Rect {
        if self.x + w > self.right + 0.5 && self.x > self.x0 { self.x = self.x0; self.y += self.line + self.gap; }
        let r = rect(self.x, self.y, w.min(self.right - self.x0), self.line);
        self.x += w + self.gap;
        r
    }
    pub fn bottom(&self) -> f32 { self.y + self.line }
}
pub fn chip_width(ui: &mut Ui, text: &str, small: &str) -> f32 { 36.0 + ui.g.measure(text, Text::new(13.0, 0).bold()) + if small.is_empty() { 0.0 } else { 6.0 + ui.g.measure(small, Text::new(12.0, 0)) } }
pub fn chip(ui: &mut Ui, r: Rect, key: &str, text: &str, small: &str) {
    let th = ui.th;
    if ui.mc() { ui.g.fill(r, th.lo); ui.g.fill(r.inset(2.0), th.panel); } else { ui.g.round(r, 8.0, th.panel); ui.g.stroke(r, 8.0, 1.0, th.line); }
    ui.item_icon(key, text, rect(r.x + 5.0, r.cy() - 10.0, 20.0, 20.0));
    let t = Text::new(13.0, th.ink).bold();
    let w = ui.g.measure(text, t);
    ui.g.text(text, rect(r.x + 29.0, r.y, w + 1.0, r.h), t);
    ui.g.text(small, rect(r.x + 35.0 + w, r.y, r.right() - r.x - 38.0 - w, r.h), Text::new(12.0, th.muted));
}
pub fn tag_width(ui: &mut Ui, icon: bool, text: &str) -> f32 { ui.g.measure(text, Text::new(12.0, 0).bold()) + 20.0 + if icon { 19.0 } else { 0.0 } }
/// Small rounded label, e.g. a farm.
pub fn tag(ui: &mut Ui, r: Rect, icon: &str, text: &str, good: bool, hot: bool) {
    let th = ui.th;
    let (bg, fg, edge) = if good { (th.done_soft, th.done_ink, if ui.mc() { th.done } else { 0 }) } else { (if ui.mc() || th.glass() { th.panel2 } else { th.panel }, if hot { th.ink } else { th.muted }, if ui.mc() { th.lo } else { th.line }) };
    ui.g.round(r, 99.0, bg);
    ui.g.stroke(r, 99.0, ui.m(1.0, 2.0), if hot { th.done } else { edge });
    let x = if icon.is_empty() { r.x + 10.0 } else { ui.icon(icon, rect(r.x + 8.0, r.cy() - 7.0, 14.0, 14.0), fg); r.x + 28.0 };
    ui.g.text(text, rect(x, r.y, r.right() - x - 4.0, r.h), Text::new(12.0, fg).bold());
}
/// Section caption with a line, and a "!" that explains it.
pub fn caption(ui: &mut Ui, r: Rect, icon: &str, text: &str, note: &str) {
    let s = Text::new(12.5, ui.th.muted).bold();
    let mut x = r.x;
    if !icon.is_empty() { ui.icon(icon, rect(x, r.cy() - 8.0, 16.0, 16.0), ui.th.muted); x += 24.0; }
    let w = ui.g.measure(text, s);
    ui.g.text(text, rect(x, r.y, w + 1.0, r.h), s);
    x += w + 8.0;
    if !note.is_empty() { x += ui.note(x, r.cy(), note) + 8.0; }
    ui.g.fill(rect(x, r.cy(), (r.right() - x).max(0.0), 1.0), if ui.th.glass() { 0xffffff1a } else { ui.th.line });
}
/// Card title with an icon and a "!".
pub fn card_title(ui: &mut Ui, r: Rect, icon: &str, text: &str, note: &str) {
    let s = Text::new(17.0, ui.th.ink).bold();
    let mut x = r.x;
    if !icon.is_empty() { ui.icon(icon, rect(x, r.cy() - 10.0, 20.0, 20.0), ui.th.accent); x += 28.0; }
    let w = ui.g.measure(text, s).min(r.right() - x - 26.0);
    ui.g.text(text, rect(x, r.y, w + 1.0, r.h), s);
    if !note.is_empty() { ui.note(x + w + 9.0, r.cy(), note); }
}
