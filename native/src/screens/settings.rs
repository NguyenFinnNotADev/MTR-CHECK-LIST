use super::*;
use crate::model::Theme as T;

/// Measured with a 198-type build: Task Manager's private memory with and without animations.
const THEMES: [(T, &str); 5] = [(T::Light, "themeLight"), (T::Dark, "themeDark"), (T::McLight, "themeMcLight"), (T::McDark, "themeMcDark"), (T::Glass, "themeGlass")];

pub fn draw(ui: &mut Ui, st: &Store, sc: &mut Screen, main: Rect, acts: &mut Acts, cmds: &mut Vec<Cmd>) {
    let (th, lang) = (ui.th, st.lang());
    let key = id("settings-h");
    let content = ui.s.content.get(&key).copied().unwrap_or(1e5);
    let off = ui.scroll("settings", main, content, 0.0);
    let (x, w) = (main.x + 24.0, (main.w - 52.0).min(980.0));
    let mut end = 0.0;
    ui.clip(main, |ui| {
        let mut y = main.y + 18.0 - off;
        let h = ui.m(36.0, 38.0);
        let (ix, iw) = (x + 18.0, w - 36.0);
        let card = |ui: &mut Ui, y: &mut f32, icon: &str, title: &str, note: &str, height: f32, f: &mut dyn FnMut(&mut Ui, f32)| {
            let r = rect(x, *y, w, 52.0 + height + 16.0);
            *y = r.bottom() + 16.0;
            if !ui.seen(r) { return; }
            ui.panel(r, 10.0);
            card_title(ui, rect(ix, r.y + 14.0, iw, 26.0), icon, t(lang, title), t(lang, note));
            f(ui, r.y + 52.0);
        };
        // language
        card(ui, &mut y, "language", "language", "noteLang", h, &mut |ui, y| {
            let all = [Lang::En, Lang::Vi, Lang::Duo];
            if let Some(n) = ui.seg("lang", ix, y, h, &["English".into(), "Tiếng Việt".into(), "Duo (EN + VI)".into()], all.iter().position(|l| *l == lang).unwrap()) { acts.push(Box::new(move |s, _| s.edit_settings(|s| s.lang = all[n]))); }
        });
        // theme
        let (tw, thh) = (((iw + 10.0) / ((iw + 10.0) / 160.0).floor().min(5.0)) - 10.0, ui.m(100.0, 104.0));
        let per = ((iw + 10.0) / (tw + 10.0)).round() as usize;
        let lines = THEMES.len().div_ceil(per) as f32;
        let row = ui.m(38.0, 44.0);
        let sound = ui.mc();
        card(ui, &mut y, "theme", "theme", "noteTheme", lines * (thh + 10.0) - 10.0 + if sound { row + 8.0 } else { 0.0 }, &mut |ui, y| {
            for (n, (id_, name)) in THEMES.into_iter().enumerate() {
                let c = rect(ix + (n % per) as f32 * (tw + 10.0), y + (n / per) as f32 * (thh + 10.0), tw, thh);
                if theme_card(ui, id_, t(lang, name), c, st.set.theme == id_) { acts.push(Box::new(move |s, _| s.edit_settings(|s| s.theme = id_))); }
            }
            if sound && check(ui, "mc-sound", ix, y + lines * (thh + 10.0) - 2.0, row, st.set.mc_sound, t(lang, "mcSound"), "") { acts.push(Box::new(|s, _| s.edit_settings(|s| s.mc_sound = !s.mc_sound))); }
        });
        // animations: the cost is written right next to the switch
        let cost = Text::new(13.0, th.ink).wrap();
        let ch = ui.g.height(t(lang, "animCost"), cost, iw - 34.0) + 16.0;
        card(ui, &mut y, "animation", "animations", "noteAnim", row + ch + 34.0, &mut |ui, y| {
            if check(ui, "anim", ix, y, row, st.anim(), t(lang, "animSwitch"), "") { acts.push(Box::new(|s, _| { let on = s.anim(); s.edit_settings(|s| s.anim = if on { "off" } else { "full" }.into()); })); }
            let c = rect(ix, y + row + 4.0, iw, ch);
            ui.g.round(c, 8.0, th.accent_soft);
            if ui.mc() { ui.g.stroke(c, 0.0, 2.0, th.lo); }
            ui.g.text("!", rect(c.x + 4.0, c.y, 22.0, c.h), Text::new(16.0, th.accent_ink).bold().center());
            ui.g.text(t(lang, "animCost"), rect(c.x + 28.0, c.y, iw - 34.0, c.h), cost);
            ui.g.text(t(lang, if st.anim() { "animFullDesc" } else { "animOffDesc" }), rect(ix, c.bottom() + 6.0, iw, 22.0), Text::new(13.0, th.muted));
        });
        // folder
        let dirs = sc.dirs.get_or_insert_with(crate::platform::litematica_dirs).clone();
        let mut f = Flow::new(ix, 0.0, iw, h, 7.0);
        let fw = ui.g.measure(t(lang, "found"), Text::new(13.0, 0)) + 4.0;
        let names: Vec<String> = dirs.iter().map(|d| d.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
        let mut spots = vec![f.next(fw)];
        for n in &names { let bw = ui.btn_width("", n); spots.push(f.next(bw)); }
        let found = if dirs.is_empty() { 0.0 } else { f.bottom() + 8.0 };
        card(ui, &mut y, "pick", "materialsDir", "noteFolder", h + 30.0 + found, &mut |ui, y| {
            let mut r = rect(ix, y, iw, h);
            if st.set.materials_dir.is_some() { let bw = ui.btn_width("", t(lang, "clear")); let b = r.take_right(bw); r.w -= 8.0; if ui.button("dir-clear", b, "", t(lang, "clear"), Btn::Plain) { acts.push(Box::new(|s, _| s.edit_settings(|s| s.materials_dir = None))); } }
            let bw = ui.btn_width("folder", t(lang, "chooseFolder"));
            let b = r.take_right(bw);
            r.w -= 8.0;
            if ui.button("dir-pick", b, "folder", t(lang, "chooseFolder"), Btn::Plain) { cmds.push(Cmd::PickFolder); }
            ui.field_frame(r, false);
            let s = ui.field_text();
            match &st.set.materials_dir { Some(d) => ui.g.text(d, rect(r.x + 12.0, r.y, r.w - 24.0, r.h), s), None => ui.g.text(t(lang, "notSet"), rect(r.x + 12.0, r.y, r.w - 24.0, r.h), s.color(th.faint)) }
            ui.g.text(t(lang, "materialsDirHint"), rect(ix, y + h + 5.0, iw, 22.0), Text::new(13.0, th.muted));
            if dirs.is_empty() { return; }
            let y = y + h + 34.0;
            ui.g.text(t(lang, "found"), spots[0].shift(0.0, y), Text::new(13.0, th.muted));
            for (n, d) in dirs.iter().enumerate() {
                let path = d.to_string_lossy().into_owned();
                let b = spots[n + 1].shift(0.0, y);
                if ui.button(("dir", n), b, "", &names[n], if st.set.materials_dir.as_ref() == Some(&path) { Btn::On } else { Btn::Plain }) { let p = path.clone(); acts.push(Box::new(move |s, _| s.edit_settings(|s| s.materials_dir = Some(p)))); }
                ui.tip(b, &path);
            }
        });
        // mini window
        card(ui, &mut y, "mini", "miniSettings", "noteMini", row * 3.0, &mut |ui, y| {
            if check(ui, "hide-main", ix, y, row, st.set.hide_main_on_mini, t(lang, "hideMainOnMini"), t(lang, "noteHideMain")) { acts.push(Box::new(|s, _| s.edit_settings(|s| s.hide_main_on_mini = !s.hide_main_on_mini))); }
            if check(ui, "on-top", ix, y + row, row, st.set.mini_on_top, t(lang, "onTop"), t(lang, "noteOnTop")) { let v = !st.set.mini_on_top; acts.push(Box::new(move |s, _| s.edit_settings(|s| s.mini_on_top = v))); cmds.push(Cmd::OnTop(v)); }
            let s = Text::new(14.0, th.ink);
            let tw = ui.g.measure(t(lang, "opacity"), s);
            let c = rect(ix, y + row * 2.0, iw, row);
            ui.g.text(t(lang, "opacity"), rect(c.x, c.y, tw + 2.0, c.h), s);
            let sw = ui.m(200.0, 300.0);
            let sh = ui.m(24.0, 40.0);
            if let Some(v) = ui.slider("opacity", rect(c.x + tw + 14.0, c.cy() - sh / 2.0, sw, sh), st.set.mini_opacity, 0.35, 1.0) { acts.push(Box::new(move |s, _| s.edit_settings(|s| s.mini_opacity = v))); }
            ui.g.text(&format!("{}%", (st.set.mini_opacity * 100.0).round()), rect(c.x + tw + sw + 28.0, c.y, 60.0, c.h), s);
            ui.note(c.x + tw + sw + ui.m(76.0, 90.0), c.cy(), t(lang, "noteOpacity"));
        });
        // backup
        let labels = [("export", "exportBackup"), ("import", "importBackup"), ("folder", "openFolder")];
        let mut f = Flow::new(ix, 0.0, iw, h, 8.0);
        let spots: Vec<Rect> = labels.iter().map(|(i, k)| { let bw = ui.btn_width(i, t(lang, k)); f.next(bw) }).collect();
        card(ui, &mut y, "export", "backup", "noteBackup", f.bottom(), &mut |ui, y| {
            for (n, (icon, k)) in labels.iter().enumerate() { if ui.button(("backup", n), spots[n].shift(0.0, y), icon, t(lang, k), Btn::Plain) { cmds.push(match n { 0 => Cmd::ExportBackup, 1 => Cmd::PickBackup, _ => Cmd::OpenData }); } }
            if let Some(m) = &sc.message { let l = spots[2].shift(0.0, y); ui.g.text(m, rect(l.right() + 12.0, l.y, 300.0, l.h), Text::new(13.0, th.muted)); }
        });
        ui.g.text(&format!("{}: {} · {} items · v{}", t(lang, "dataInfo"), st.db.info, st.db.items.len(), env!("CARGO_PKG_VERSION")), rect(x, y, w, 22.0), Text::new(13.0, th.muted));
        end = y + 40.0 + off - main.y;
    });
    ui.s.content.insert(key, end);
}
/// Switch with a label; the label can be clicked too.
#[allow(clippy::too_many_arguments)]
fn check(ui: &mut Ui, k: &str, x: f32, y: f32, h: f32, on: bool, label: &str, note: &str) -> bool {
    let s = Text::new(14.0, ui.th.ink);
    let sw = ui.m(44.0, 32.0);
    let tw = ui.g.measure(label, s);
    let a = ui.switch(k, x, y + h / 2.0, on);
    let r = rect(x + sw + 11.0, y, tw + 2.0, h);
    ui.g.text(label, r, s);
    if !note.is_empty() { ui.note(r.right() + 9.0, y + h / 2.0, note); }
    a || (ui.hover(r) && std::mem::take(&mut ui.i.pressed))
}
fn theme_card(ui: &mut Ui, which: T, name: &str, r: Rect, on: bool) -> bool {
    let th = ui.th;
    let a = ui.press(id(("theme", name)), r);
    let v = ui.spring(id(("theme-h", name)), if a.held { -1.0 } else if a.hover { 1.0 } else { 0.0 }, true);
    let c = if ui.mc() { r.shift(0.0, if a.held { 2.0 } else { 0.0 }) } else { r.shift(0.0, -2.0 * v) };
    if ui.mc() { ui.g.nine(if on || a.hover { "ui/mc/button_highlighted" } else { "ui/mc/button" }, c, 3.0, 6.0); }
    else { if th.glass() { ui.g.round(c, 14.0, 0xffffff12); } else { ui.g.round(c, 10.0, th.panel); } ui.g.stroke(c, if th.glass() { 14.0 } else { 10.0 }, 2.0, if on { th.accent } else if a.hover { th.edge } else { th.line }); }
    // a tiny window in that theme
    let s = rect(c.x + 9.0, c.y + 9.0, c.w - 18.0, 56.0);
    let p = crate::theme::theme(which);
    ui.g.round(s, 6.0, p.bg);
    if p.glass() { ui.g.gradient(s, 6.0, (s.x, s.y), (s.right(), s.bottom()), &[(0.0, 0x17408fff), (0.5, 0x0a1226ff), (1.0, 0x2f69a8ff)]); }
    if p.mc() { ui.g.fill(s, if p.dark { 0x3b2a1eff } else { 0xc8b77aff }); }
    let side = rect(s.x + 6.0, s.y + 6.0, 24.0, s.h - 12.0);
    let a1 = rect(side.right() + 5.0, side.y, s.right() - side.right() - 11.0, (side.h - 5.0) / 2.0);
    let a2 = a1.shift(0.0, a1.h + 5.0);
    for (b, fill) in [(side, p.panel), (a1, p.panel), (a2, p.accent)] {
        if p.mc() { ui.g.fill(b, if fill == p.accent { p.accent } else { p.panel }); ui.g.fill(rect(b.x, b.y, b.w, 2.0), p.hi); ui.g.fill(rect(b.x, b.bottom() - 2.0, b.w, 2.0), p.lo); }
        else { ui.g.round(b, 3.0, if p.glass() && fill == p.panel { 0xffffff30 } else { fill }); if !p.glass() && fill == p.panel { ui.g.stroke(b, 3.0, 1.0, p.line); } }
    }
    ui.g.stroke(s, 6.0, 1.0, th.line);
    let fg = if ui.mc() { if on || a.hover { 0xffffa0ff } else { 0xffffffff } } else if on { th.accent_ink } else { th.ink };
    ui.g.text(name, rect(c.x + 11.0, s.bottom() + 4.0, c.w - 18.0, c.bottom() - s.bottom() - 8.0), Text::new(13.0, fg).bold().shadow(if ui.mc() { 0x3f3f3fff } else { 0 }));
    if a.focus { ui.g.stroke(c.inset(-3.0), 12.0, 2.0, th.accent); }
    a.clicked && !on
}
