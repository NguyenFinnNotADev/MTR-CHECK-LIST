//! The small always-on-top window with what is being collected.
use super::*;

pub fn draw(ui: &mut Ui, st: &mut Store, cmds: &mut Vec<Cmd>) {
    let mut acts: Vec<Box<dyn FnOnce(&mut Store)>> = vec![];
    ui.begin_content(false);
    // typed numbers are kept when the field is left
    if let Some((f, key, text)) = ui.s.mini_draft.take() { if ui.is_focus(f) { ui.s.mini_draft = Some((f, key, text)); } else if let Ok(n) = text.parse() { st.set_collected(&key, n); } }
    if st.undo.as_ref().is_some_and(|u| u.at.elapsed().as_secs() >= UNDO_SECS) { st.undo = None; }
    let (th, lang, pad) = (ui.th, st.lang(), 8.0);
    let toast = undo_rect(ui, st).map(|r| if ui.mc() { rect(ui.w - r.w.min(ui.w), 0.0, r.w.min(ui.w), r.h) } else { rect(((ui.w - r.w) / 2.0).max(4.0), r.y, r.w.min(ui.w - 8.0), r.h) });
    ui.masks.extend(toast);
    // top line
    let h = ui.m(34.0, 36.0);
    let names: Vec<String> = st.projects.iter().map(|p| p.name.clone()).collect();
    let at = st.projects.iter().position(|p| Some(&p.id) == st.set.current_project.as_ref()).unwrap_or(0);
    let main = rect(ui.w - pad - 36.0, pad, 36.0, h);
    if ui.button("show-main", main, "main", "", Btn::Plain) { cmds.push(Cmd::ShowMain); }
    ui.tip(main, t(lang, "miniMain"));
    let pin = rect(main.x - 42.0, pad, 36.0, h);
    if ui.button("pin", pin, "pin", "", if st.set.mini_on_top { Btn::On } else { Btn::Plain }) { let v = !st.set.mini_on_top; acts.push(Box::new(move |s| s.edit_settings(|s| s.mini_on_top = v))); cmds.push(Cmd::OnTop(v)); }
    ui.tip(pin, t(lang, "onTop"));
    if let Some(n) = ui.dropdown("mini-build", rect(pad, pad, pin.x - pad - 6.0, h), &names, at) { let k = st.projects[n].id.clone(); acts.push(Box::new(move |s| { let tab = s.tab; s.select_project(&k); s.tab = tab; })); }
    ui.g.fill(rect(0.0, pad * 2.0 + h, ui.w, 1.0), th.line);

    // groups: those with something being collected first
    struct G<'a> { g: &'a Group, col: Vec<&'a Item>, rest: Vec<&'a Item> }
    let mut gs: Vec<G> = vec![];
    let cur = st.current();
    for it in cur.iter().flat_map(|p| &p.items).filter(|i| i.status != Status::Done) {
        let Some(g) = st.db.items.get(&it.key).and_then(|d| st.db.group(&d.group)) else { continue };
        let n = gs.iter().position(|x| x.g.id == g.id).unwrap_or_else(|| { gs.push(G { g, col: vec![], rest: vec![] }); gs.len() - 1 });
        if it.status == Status::Collecting { gs[n].col.push(it) } else { gs[n].rest.push(it) }
    }
    for g in &mut gs { g.rest.sort_by(|a, b| b.total.cmp(&a.total)); }
    let (active, mut rest): (Vec<G>, Vec<G>) = gs.into_iter().partition(|g| !g.col.is_empty());
    rest.sort_by(|a, b| b.rest.len().cmp(&a.rest.len()));
    let map = cur.and_then(|p| st.map_of(p));

    let view = rect(0.0, pad * 2.0 + h + 1.0, ui.w, ui.h - pad * 2.0 - h - 1.0);
    let hk = id("mini-h");
    let content = ui.s.content.get(&hk).copied().unwrap_or(1e5);
    let off = ui.scroll("mini", view, content, 0.0);
    let mut end = 0.0;
    ui.clip(view, |ui| {
        let (x, w) = (pad, ui.w - 2.0 * pad - 4.0);
        let mut y = view.y + pad - off;
        if active.is_empty() { let s = Text::new(13.0, th.muted).center().wrap(); let hh = ui.g.height(t(lang, "miniEmpty"), s, w - 16.0); ui.g.text(t(lang, "miniEmpty"), rect(x + 8.0, y + 6.0, w - 16.0, hh), s); y += hh + 18.0; }
        let mut group = |ui: &mut Ui, y: f32, g: &G| -> f32 {
            let k = id(("mini-g", &g.g.id));
            let open = ui.s.mini_open.contains(&k);
            let v = ui.spring(k ^ 1, if open { 1.0 } else { 0.0 }, false).clamp(0.0, 1.0);
            let (hh, oh) = (ui.m(38.0, 42.0), ui.m(32.0, 36.0));
            let hs: Vec<f32> = g.col.iter().map(|i| item_height(ui, st, i, w)).collect();
            let r = rect(x, y, w, hh + hs.iter().sum::<f32>() + g.rest.len() as f32 * oh * v + ui.m(0.0, 4.0));
            if !ui.seen(r) { return r.bottom() + 8.0; }
            ui.panel(r, 10.0);
            let mut right = r.right() - 8.0;
            if !g.rest.is_empty() {
                let label = format!("{} ({})", t(lang, if g.col.is_empty() { "none" } else { "sameGroup" }), g.rest.len());
                let bw = ui.g.measure(&label, Text::new(12.0, 0).bold()) + 34.0;
                right -= bw;
                let b = rect(right, y + 6.0, bw, hh - 12.0);
                if ui.button((k, "open"), b, "", "", Btn::Plain) { if open { ui.s.mini_open.remove(&k); } else { ui.s.mini_open.insert(k); } ui.busy = true; }
                let c = if ui.mc() { 0xffffffff } else { th.ink };
                ui.icon_turned("chevron", rect(b.x + 9.0, b.cy() - 6.0, 12.0, 12.0), c, 90.0 * v);
                ui.g.text(&label, rect(b.x + 25.0, b.y, bw - 28.0, b.h), Text::new(12.0, c).bold());
            }
            ui.g.text(group_name(g.g, lang).0, rect(x + 12.0, y, right - x - 18.0, hh), Text::new(14.0, th.ink).bold());
            let mut iy = y + hh;
            for (it, h) in g.col.iter().zip(hs) { item(ui, st, map, it, rect(x + ui.m(1.0, 4.0), iy, w - ui.m(2.0, 8.0), h), &mut acts); iy += h; }
            if v > 0.001 {
                ui.clip(rect(x, iy, w, r.bottom() - iy), |ui| for (n, it) in g.rest.iter().enumerate() {
                    let c = rect(x + 4.0, iy + n as f32 * oh, w - 8.0, oh);
                    if !ui.seen(c) { continue; }
                    let a = ui.press(id(("mini-other", &it.key)), c);
                    if a.hover || a.focus { ui.g.round(c, 6.0, th.panel2); }
                    let name = item_name(&st.db, &it.key, &it.name, lang).0;
                    ui.item_icon(&it.key, name, rect(c.x + 7.0, c.cy() - 11.0, 22.0, 22.0));
                    let q = num(it.total);
                    let qw = ui.g.measure(&q, Text::new(13.0, 0));
                    ui.g.text(name, rect(c.x + 36.0, c.y, c.w - qw - 50.0, c.h), Text::new(13.0, th.ink));
                    ui.g.text(&q, rect(c.x, c.y, c.w - 8.0, c.h), Text::new(13.0, th.muted).right());
                    ui.tip(c, t(lang, "noteMiniOther"));
                    if a.clicked { let k = it.key.clone(); acts.push(Box::new(move |s| s.set_status(&[k], Status::Collecting))); }
                });
            }
            r.bottom() + 8.0
        };
        for g in &active { y = group(ui, y, g); }
        if !rest.is_empty() {
            let k = id("mini-rest");
            let open = active.is_empty() || ui.s.mini_open.contains(&k);
            let c = rect(x, y, w, 28.0);
            let a = ui.press(k, c);
            let v = ui.spring(k ^ 1, if open { 90.0 } else { 0.0 }, true);
            let fg = if a.hover { th.ink } else { th.muted };
            ui.icon_turned("chevron", rect(x + 3.0, c.cy() - 6.0, 12.0, 12.0), fg, v);
            ui.g.text(&format!("{} ({})", t(lang, "otherGroups"), rest.len()), rect(x + 20.0, y, w - 20.0, 28.0), Text::new(13.0, fg).bold());
            if a.clicked && !active.is_empty() { if open { ui.s.mini_open.remove(&k); } else { ui.s.mini_open.insert(k); } ui.busy = true; }
            y += 34.0;
            if open { for g in &rest { y = group(ui, y, g); } }
        }
        end = y + off - view.y + 8.0 + if toast.is_some() { 56.0 } else { 0.0 };
    });
    ui.s.content.insert(hk, end);
    ui.masks.clear();
    let mut late: Acts = vec![];
    if let Some(r) = toast { undo_toast(ui, st, r, &mut late); }
    if !late.is_empty() { acts.push(Box::new(|s| s.run_undo())); }
    for a in acts { a(st); }
}
fn controls(ui: &mut Ui, st: &Store, it: &Item) -> Vec<(f32, String)> {
    let s = st.db.stack(&it.key);
    let mut v: Vec<(f32, String)> = vec![(ui.m(72.0, 84.0), String::new())];
    for l in [format!("−{s}"), format!("+{s}"), "+1 Shulker".into()] { let w = ui.btn_width("", &l) - 6.0; v.push((w, l)); }
    if craftable(&st.db, &it.key) { v.push((34.0, "\u{1}".into())); }
    v
}
fn item_height(ui: &mut Ui, st: &Store, it: &Item, w: f32) -> f32 {
    let mut f = Flow::new(0.0, 0.0, w - 66.0, ui.m(30.0, 36.0), 5.0);
    for c in controls(ui, st, it) { f.next(c.0); }
    let top = ui.m(44.0, 50.0) + if st.current().and_then(|p| st.map_of(p)).is_some_and(|m| m.item_notes.contains_key(&it.key)) { 18.0 } else { 0.0 };
    let raw = ui.s.mini_open.contains(&id(("mini-raw", &it.key)));
    let v = ui.spring(id(("mini-raw-v", &it.key)), if raw { 1.0 } else { 0.0 }, false).clamp(0.0, 1.0);
    let extra = if v > 0.0 { let (n, m) = raw_materials(&st.db, &it.key, it.total); 60.0 + n.0.len() as f32 * ui.m(27.0, 28.0) + if m.0.is_empty() { 0.0 } else { 14.0 + m.0.len().min(6) as f32 * 30.0 } } else { 0.0 };
    12.0 + top + f.bottom() + 10.0 + extra * v
}
fn item(ui: &mut Ui, st: &Store, map: Option<&GameMap>, it: &Item, r: Rect, acts: &mut Vec<Box<dyn FnOnce(&mut Store)>>) {
    let (th, lang) = (ui.th, st.lang());
    ui.g.fill(r, th.col_soft);
    ui.g.fill(rect(r.x, r.y, 4.0, r.h), th.col);
    ui.g.fill(rect(r.x, r.y, r.w, 1.0), th.line);
    let i = rect(r.x + 14.0, r.y + 10.0, r.w - 24.0, r.h - 16.0);
    let name = item_name(&st.db, &it.key, &it.name, lang).0;
    let (mut sx, mut sy) = (1.0, 1.0);
    if let Some(t) = ui.since_change(id(("mini-pop", &it.key)), it.collected).filter(|t| *t < 0.5 && ui.anim) { ui.busy = true; let w = (t * 25.0).cos() * (-t * 9.0).exp() * 0.28; (sx, sy) = (1.0 + w, 1.0 - w); }
    ui.item_icon(&it.key, name, rect(i.x, i.y + 2.0, 32.0, 32.0).scaled(sx, sy));
    let (a, b) = (num(it.collected), format!("/ {}", num(it.total)));
    let qw = ui.g.measure(&a, Text::new(14.0, 0).bold()).max(ui.g.measure(&b, Text::new(12.0, 0)));
    ui.g.text(&a, rect(i.x, i.y - 2.0, i.w, 20.0), Text::new(14.0, th.ink).bold().right());
    ui.g.text(&b, rect(i.x, i.y + ui.m(17.0, 21.0), i.w, 18.0), Text::new(12.0, th.muted).right());
    let nw = i.w - 42.0 - qw - 10.0;
    ui.g.text(name, rect(i.x + 42.0, i.y - 2.0, nw, 21.0), Text::new(13.5, th.ink).bold());
    ui.bar(("mini-bar", &it.key), rect(i.x + 42.0, i.y + ui.m(24.0, 25.0), nw, ui.m(8.0, 12.0)), it.ratio());
    let mut y = i.y + ui.m(44.0, 50.0);
    if let Some(n) = map.and_then(|m| m.item_notes.get(&it.key)) { ui.g.text(&format!("✎ {n}"), rect(i.x, y - 6.0, i.w, 18.0), Text::new(12.0, th.accent_ink).bold()); y += 18.0; }
    // done, on the right
    let h = ui.m(30.0, 36.0);
    let db = rect(i.right() - 34.0, y, 34.0, h);
    let k = it.key.clone();
    if ui.button(("mini-done", &it.key), db, if ui.mc() { "check" } else { "" }, "", if ui.mc() { Btn::Plain } else { Btn::Primary }) { acts.push(Box::new(move |s| s.set_status(&[k], Status::Done))); }
    if !ui.mc() { ui.g.round(db, if th.glass() { 99.0 } else { 8.0 }, th.done); ui.icon("check", rect(db.cx() - 8.0, db.cy() - 8.0, 16.0, 16.0), 0xffffffff); }
    ui.tip(db, t(lang, "done"));
    let stack = st.db.stack(&it.key);
    let mut f = Flow::new(i.x, y, i.w - 42.0, h, 5.0);
    let raw = id(("mini-raw", &it.key));
    for (n, (w, label)) in controls(ui, st, it).into_iter().enumerate() {
        let b = f.next(w);
        if n == 0 {
            let fid = id(("mini-amount", &it.key));
            let mut text = ui.s.mini_draft.as_ref().filter(|d| d.0 == fid).map_or(it.collected.to_string(), |d| d.2.clone());
            let focus = ui.is_focus(fid);
            ui.field_frame(b, focus);
            let s = ui.field_text().bold();
            let e = ui.edit(fid, rect(b.x + 9.0, b.y, b.w - 16.0, b.h), &mut text, "0", s);
            if e.changed { text.retain(|c| c.is_ascii_digit()); text.truncate(12); ui.s.mini_draft = Some((fid, it.key.clone(), text)); }
            if e.enter || e.esc { ui.unfocus(); ui.busy = true; }
            continue;
        }
        if label == "\u{1}" {
            let on = ui.s.mini_open.contains(&raw);
            if ui.button((raw, 1), b, "raw", "", if on { Btn::On } else { Btn::Plain }) { if on { ui.s.mini_open.remove(&raw); } else { ui.s.mini_open.insert(raw); } ui.busy = true; }
            ui.tip(b, t(lang, "showRaw"));
            continue;
        }
        if ui.button(("mini-ctl", n, &it.key), b, "", &label, Btn::Plain) {
            let v = match n { 1 => it.collected.saturating_sub(stack), 2 => it.collected + stack, _ => it.collected + 27 * stack };
            let k = it.key.clone();
            acts.push(Box::new(move |s| s.set_collected(&k, v)));
        }
    }
    let y = f.bottom() + 8.0;
    if r.bottom() - y > 24.0 { ui.clip(rect(r.x, y, r.w, r.bottom() - y), |ui| list::raw_table(ui, st, it, rect(i.x, y + 4.0, i.w, r.bottom() - y), false, raw_materials(&st.db, &it.key, it.total).0 .0.len())); }
}
