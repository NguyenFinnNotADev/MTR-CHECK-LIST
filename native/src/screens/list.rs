//! The material list of one build.
use super::*;
use crate::theme::Theme;

const LEAVE: f32 = 0.42;

pub fn draw(ui: &mut Ui, st: &Store, sc: &mut Screen, main: Rect, acts: &mut Acts, cmds: &mut Vec<Cmd>) {
    let lang = st.lang();
    let Some(c) = sc.view(st) else { return empty(ui, lang, main, cmds) };
    let (p, map, view) = (c.project.clone(), c.map.clone(), c.view.clone());
    // rows that finished sliding away
    let gone: Vec<String> = sc.leaving.iter().filter(|x| x.1.elapsed().as_secs_f32() >= LEAVE).map(|x| x.0.clone()).collect();
    for k in gone { sc.leaving.remove(&k); acts.push(Box::new(move |s, _| s.toggle_done(&k))); ui.busy = true; }

    let glass = ui.th.glass();
    let head_h = ui.m(150.0, 168.0);
    let head = if glass { rect(main.x + 14.0, 10.0, main.w - 28.0, head_h + 4.0) } else { rect(main.x, 0.0, main.w, head_h) };
    let top = if glass { head.bottom() + 10.0 } else { head.bottom() };
    let wide = ui.w >= 1200.0 && view.missing().count() > 1;
    let toc_w = if wide { ui.m(206.0, 262.0) } else { 0.0 };
    let body = if glass { rect(main.x, 0.0, main.w - toc_w, ui.h) } else { rect(main.x, top, main.w - toc_w, ui.h - top) };
    let pad_top = top - body.y;
    if glass { ui.masks.push(head); }
    rows(ui, st, sc, body, pad_top, &p, map.as_deref(), &view, acts);
    if wide { index(ui, st, sc, rect(main.right() - toc_w, top, toc_w, ui.h - top), &view, acts); }
    if glass {
        ui.masks.pop();
        let surf = ui.surf;
        ui.g.liquid(head, 24.0, surf);
        ui.g.round(head, 24.0, 0x10142680);
        ui.g.stroke(head, 24.0, 1.0, 0xffffff29);
        ui.shine(head, 24.0);
    }
    header(ui, st, sc, head.inset(if glass { 2.0 } else { 0.0 }), &p, map.as_deref(), acts, cmds);
}

fn empty(ui: &mut Ui, lang: Lang, main: Rect, cmds: &mut Vec<Cmd>) {
    let th = ui.th;
    let y = main.h / 2.0 - 150.0;
    ui.g.image("writable_book", rect(main.cx() - 48.0, y, 96.0, 96.0), 1.0, true);
    ui.g.text(t(lang, "emptyTitle"), rect(main.x, y + 110.0, main.w, 40.0), Text::new(24.0, th.ink).bold().center());
    ui.g.text(t(lang, "emptyText"), rect(main.cx() - 230.0, y + 152.0, 460.0, 60.0), Text::new(14.0, th.muted).center().wrap());
    let w = ui.btn_width("pick", t(lang, "pickFile")) + 20.0;
    if ui.button("pick-big", rect(main.cx() - w / 2.0, y + 224.0, w, 42.0), "pick", t(lang, "pickFile"), Btn::Primary) { cmds.push(Cmd::PickList); }
    ui.g.text(t(lang, "noteImport"), rect(main.cx() - 260.0, y + 280.0, 520.0, 70.0), Text::new(13.0, th.muted).center().wrap());
}

// ---------- header ----------
#[allow(clippy::too_many_arguments)]
fn header(ui: &mut Ui, st: &Store, sc: &mut Screen, r: Rect, p: &Project, map: Option<&GameMap>, acts: &mut Acts, cmds: &mut Vec<Cmd>) {
    let (th, lang) = (ui.th, st.lang());
    let i = rect(r.x + 20.0, r.y + 14.0, r.w - 40.0, r.h - 26.0);
    // title
    let bh = ui.m(34.0, 36.0);
    let mw = ui.btn_width("mini", t(lang, "miniBtn"));
    let mut right = i.right() - 44.0;
    if ui.button("menu", rect(right, i.y, 44.0, bh), "menu", "", Btn::Plain) { acts.push(Box::new(|_, s| s.menu = true)); }
    right -= mw + 10.0;
    let mini = rect(right, i.y, mw, bh);
    if ui.button("mini", mini, "mini", t(lang, "miniBtn"), Btn::Plain) { cmds.push(Cmd::OpenMini); }
    ui.tip(mini, t(lang, "noteMini"));
    let name = map.map_or("—", |m| m.name.as_str());
    let pill = ui.g.measure(name, Text::new(12.0, 0).bold()) + 20.0;
    let h1 = Text::new(22.0, th.ink).bold();
    let tw = ui.g.measure(&p.name, h1).min(right - i.x - pill - 26.0);
    ui.g.text(&p.name, rect(i.x, i.y, tw + 2.0, bh), h1);
    let pr = rect(i.x + tw + 12.0, i.y + (bh - 25.0) / 2.0, pill, 25.0);
    ui.g.round(pr, 99.0, th.accent_soft);
    if ui.mc() { ui.g.stroke(pr, 0.0, 2.0, th.lo); }
    ui.g.text(name, pr, Text::new(12.0, th.accent_ink).bold().center());
    // progress, by blocks
    let y = i.y + bh + 6.0;
    let q = project_qty(p);
    let shown = ui.spring(id(("pct", &p.id)), ratio(q) as f32, false) as f64;
    let shown = if (shown - ratio(q)).abs() < 0.0006 { ratio(q) } else { shown };
    let big = Text::new(ui.m(29.0, 32.0), if ui.mc() { th.accent_ink } else { th.accent }).bold();
    let label = pct(shown);
    let pw = ui.g.measure(&pct(ratio(q)), big).max(ui.g.measure(&label, big));
    ui.g.text(&label, rect(i.x, y, pw + 2.0, 36.0), big);
    let info = format!("{} / {} {} · {} / {} {}", num(q.0), num(q.1), t(lang, "blocks"), count(p, Status::Done), p.items.len(), t(lang, "types"));
    let iw = ui.g.measure(&info, Text::new(13.0, 0));
    let nx = i.right() - ui.m(17.0, 20.0);
    ui.note(nx, y + 18.0, t(lang, "noteProgress"));
    ui.g.text(&info, rect(nx - iw - 9.0, y, iw + 2.0, 36.0), Text::new(13.0, th.muted));
    let bx = i.x + pw + 14.0;
    let bhh = ui.m(10.0, 16.0);
    ui.bar(("bar", &p.id), rect(bx, y + 18.0 - bhh / 2.0, nx - iw - 24.0 - bx, bhh), ratio(q));
    // tools
    let y = y + 44.0;
    let h = ui.m(36.0, 38.0);
    let filters = ["all", "none", "collecting", "done"];
    let n = [p.items.len(), count(p, Status::None), count(p, Status::Collecting), count(p, Status::Done)];
    let items: Vec<String> = filters.iter().zip(n).map(|(k, n)| format!("{} {n}", t(lang, k))).collect();
    let sorts = ["sortFarm", "sortQty", "sortName"].map(|k| t(lang, k).to_string());
    let sw = ui.m(172.0, 210.0);
    let seg = ui.seg_width(&items);
    let note_w = ui.m(17.0, 20.0) + 8.0;
    let room = i.w - seg - sw - 44.0 - note_w - 22.0;
    let mut text = st.search.clone();
    let w = ui.search("search", i.x, y, h, room.clamp(h, 320.0), &mut text, t(lang, "search"));
    if text != st.search { acts.push(Box::new(move |s, _| { s.search = text; s.rev += 1; })); }
    if ui.enabled && ui.i.ctrl && ui.key(0x46) { ui.focus("search"); ui.busy = true; }
    let sel = filters.iter().position(|f| *f == st.set.status_filter).unwrap_or(0);
    if let Some(n) = ui.seg("filter", i.x + w + 8.0, y, h, &items, sel) { acts.push(Box::new(move |s, _| s.edit_settings(|s| s.status_filter = filters[n].into()))); }
    let rb = rect(i.right() - 38.0, y, 38.0, h);
    if ui.button("reverse", rb, "sort", "", if st.set.reverse { Btn::On } else { Btn::Plain }) { acts.push(Box::new(|s, _| s.edit_settings(|s| s.reverse = !s.reverse))); }
    ui.tip(rb, t(lang, "reverse"));
    let dr = rect(rb.x - sw - 5.0, y, sw, h);
    let all = [Sort::Farm, Sort::Qty, Sort::Name];
    if let Some(n) = ui.dropdown("sort", dr, &sorts, all.iter().position(|s| *s == st.set.sort).unwrap()) { acts.push(Box::new(move |s, _| s.edit_settings(|s| s.sort = all[n]))); }
    ui.note(dr.x - note_w, y + h / 2.0, t(lang, "noteSort"));
    let _ = sc;
}

/// The "⋯" menu of a build.
pub fn menu(ui: &mut Ui, st: &Store, sc: &mut Screen, main: Rect, acts: &mut Acts) {
    let lang = st.lang();
    let Some(p) = st.current() else { sc.menu = false; return };
    let items = [("history", "history"), ("rename", "rename"), ("maps", "changeMap"), ("duplicate", "duplicate"), ("reset", "reset"), ("delete", "delete")];
    let (h, w) = (ui.m(34.0, 36.0), items.iter().map(|x| ui.g.measure(t(lang, x.1), Text::new(14.0, 0).bold())).fold(150.0, f32::max) + 62.0);
    let off = if ui.th.glass() { 16.0 } else { 0.0 };
    let r = rect(main.right() - 20.0 - off - w, 54.0 + off * 0.75, w, items.len() as f32 * h + 12.0);
    let v = ui.spring_from(id("menu-open"), 0.75, 1.0, true);
    ui.floating(rect(r.right() - r.w * v, r.y, r.w * v, r.h * v), 10.0);
    let mut hit = None;
    for (n, (icon, key)) in items.into_iter().enumerate() {
        let c = rect(r.x + 6.0, r.y + 6.0 + n as f32 * h, r.w - 12.0, h);
        let a = ui.press(id(("menu", n)), c);
        if a.hover || a.focus { ui.g.round(c, 8.0, if ui.mc() { ui.th.accent_soft } else { ui.th.panel2 }); }
        let fg = if key == "delete" { ui.th.danger_ink } else { ui.th.ink };
        ui.icon(icon, rect(c.x + 10.0, c.cy() - 9.0, 18.0, 18.0), fg);
        ui.g.text(t(lang, key), rect(c.x + 38.0, c.y, c.w - 42.0, c.h), Text::new(14.0, fg).bold());
        if a.clicked { hit = Some(n); }
    }
    let close = hit.is_some() || ui.key(vk::ESC) || (ui.i.pressed && !r.has(ui.i.mouse));
    if close { ui.i.pressed = false; acts.push(Box::new(|_, s| s.menu = false)); }
    let (k, name) = (p.id.clone(), p.name.clone());
    use dialogs::Do;
    match hit {
        Some(0) => acts.push(Box::new(|_, s| s.dialog = Some(Dialog::History))),
        Some(1) => acts.push(Box::new(move |_, s| s.dialog = Some(Dialog::prompt("rename", name, Do::RenameProject(k))))),
        Some(2) => acts.push(Box::new(|_, s| s.dialog = Some(Dialog::MoveProject))),
        Some(3) => acts.push(Box::new(move |s, _| s.duplicate(&k))),
        Some(4) => acts.push(Box::new(move |_, s| s.dialog = Some(Dialog::confirm("confirmReset", "reset", Do::Reset(k))))),
        Some(5) => acts.push(Box::new(move |_, s| s.dialog = Some(Dialog::confirm("confirmDeleteProject", "delete", Do::DeleteProject(k))))),
        _ => {}
    }
}

/// Group index on the right.
fn index(ui: &mut Ui, st: &Store, _sc: &mut Screen, r: Rect, v: &View, acts: &mut Acts) {
    let (th, lang) = (ui.th, st.lang());
    let r = if ui.mc() { let r = rect(r.x, r.y + 2.0, r.w - 14.0, r.h - 16.0); ui.panel(r, 0.0); r.inset(4.0) } else { rect(r.x, r.y, r.w - 8.0, r.h) };
    let line = ui.m(25.0, 28.0);
    let secs = [("farmOwned", &v.farm_owned), ("farmNotOwned", &v.farm_missing), ("nonFarmable", &v.not_farmable)];
    let content: f32 = secs.iter().filter(|s| !s.1.is_empty()).map(|s| 34.0 + s.1.len() as f32 * line).sum::<f32>() + 20.0;
    let off = ui.scroll("toc", r, content, 0.0);
    let by_qty = st.set.sort == Sort::Qty;
    ui.clip(r, |ui| {
        let mut y = r.y - off;
        for (title, groups) in secs.into_iter().filter(|s| !s.1.is_empty()) {
            let c = rect(r.x + 8.0, y + 6.0, r.w - 24.0, 24.0);
            let unit = t(lang, if by_qty { "blocks" } else { "doneOfTypes" });
            let uw = ui.g.measure(unit, Text::new(12.0, 0));
            ui.g.text(t(lang, title), rect(c.x, c.y, c.w - uw - 6.0, c.h), Text::new(12.0, th.muted).bold());
            ui.g.text(unit, c, Text::new(12.0, th.muted).right());
            y += 34.0;
            for g in groups {
                let c = rect(r.x, y, r.w - 12.0, line);
                y += line;
                if !ui.seen(c) { continue; }
                let a = ui.press(id(("toc", &g.key)), c);
                let k = ui.spring(id(("toc-h", &g.key)), if a.hover { 1.0 } else { 0.0 }, true);
                if a.hover || a.focus { ui.g.round(c, 6.0, th.accent_soft); }
                let fg = if a.hover { th.accent_ink } else { th.muted };
                let n = if by_qty { num(g.qty) } else { format!("{}/{}", g.done, g.types) };
                let nw = ui.g.measure(&n, Text::new(13.0, 0));
                ui.g.text(st.db.group(&g.group).map_or("?", |x| group_name(x, lang).0), rect(c.x + 8.0 + 3.0 * k, c.y, c.w - nw - 24.0, c.h), Text::new(13.0, fg));
                ui.g.text(&n, rect(c.x, c.y, c.w - 8.0, c.h), Text::new(13.0, fg).right());
                if a.clicked { let k = g.key.clone(); acts.push(Box::new(move |s, sc| { s.closed.remove(&k); sc.jump = Some(k); s.rev += 1; })); }
            }
        }
    });
}

// ---------- groups and rows ----------
struct Cx<'a> { st: &'a Store, p: &'a Project, map: Option<&'a GameMap>, keys: Vec<(String, f32)>, y0: f32 }

#[allow(clippy::too_many_arguments)]
fn rows(ui: &mut Ui, st: &Store, sc: &mut Screen, body: Rect, pad_top: f32, p: &Project, map: Option<&GameMap>, v: &View, acts: &mut Acts) {
    let (th, lang) = (ui.th, st.lang());
    let last_h = id(("list-h", &p.id));
    let content = ui.s.content.get(&last_h).copied().unwrap_or(1e5);
    let off = ui.scroll(("list", &p.id), body, content, pad_top);
    let (x, w) = (body.x + 20.0, body.w - 40.0);
    let mut cx = Cx { st, p, map, keys: vec![], y0: body.y - off };
    let mut end = 0.0;
    ui.clip(body, |ui| {
        let mut y = body.y - off + pad_top + 2.0;
        let gap = ui.m(12.0, 12.0);
        if v.is_empty() { ui.g.text(t(lang, "noResults"), rect(x, y + 60.0, w, 30.0), Text::new(14.0, th.muted).center()); end = 200.0; return; }
        // zone title
        let s = Text::new(17.0, th.ink).bold();
        if v.missing_types > 0 {
            let tw = ui.g.measure(t(lang, "zoneMissing"), s);
            ui.g.text(t(lang, "zoneMissing"), rect(x, y, tw + 2.0, 30.0), s);
            ui.g.text(&format!("{} {} · {} {}", v.missing_types, t(lang, "types"), num(v.missing_qty), t(lang, "blocks")), rect(x + tw + 10.0, y + 1.0, w - tw - 190.0, 30.0), Text::new(13.0, th.muted));
        }
        if st.search.is_empty() {
            let keys: Vec<String> = v.missing().map(|g| g.key.clone()).chain(v.done.iter().map(|g| format!("o-{}", g.key))).collect();
            let all = keys.iter().all(|k| st.closed.contains(k));
            let label = t(lang, if all { "expandAll" } else { "collapseAll" });
            let bw = ui.btn_width("", label);
            if ui.button("collapse-all", rect(x + w - bw, y, bw, 30.0), "", label, Btn::Link) { acts.push(Box::new(move |s, _| { if all { s.closed.clear(); } else { s.closed.extend(keys); } s.rev += 1; })); }
        }
        y += 38.0;
        for (title, icon, note, groups) in [("farmOwned", "plan", "noteFarmOwned", &v.farm_owned), ("farmNotOwned", "build", "noteFarmMissing", &v.farm_missing), ("nonFarmable", "nonfarm", "noteNotFarmable", &v.not_farmable)] {
            if groups.is_empty() { continue; }
            caption(ui, rect(x, y, w, 24.0), icon, &format!("{} · {} {}", t(lang, title), groups.len(), t(lang, "groupsN")), t(lang, note));
            y += 24.0 + gap;
            for g in groups { y = group(ui, sc, &mut cx, acts, g, x, y, w, false) + gap; }
        }
        if !v.unclassified.is_empty() {
            caption(ui, rect(x, y, w, 24.0), "unknown", t(lang, "unclassified"), t(lang, "noteUnclassified"));
            y += 24.0 + gap;
            let h = ui.m(52.0, 56.0);
            let r = rect(x, y, w, h * v.unclassified.len() as f32);
            ui.panel(r, 10.0);
            for (n, &i) in v.unclassified.iter().enumerate() {
                let it = &p.items[i];
                let c = rect(x, y + n as f32 * h, w, h);
                if n > 0 { ui.g.fill(rect(c.x + 1.0, c.y, c.w - 2.0, 1.0), th.line); }
                ui.slot(&it.key, &it.name, rect(c.x + 14.0, c.cy() - 20.0, 40.0, 40.0), false);
                let label = t(lang, "classify");
                let bw = ui.btn_width("", label);
                if ui.button(("classify", &it.key), rect(c.right() - bw - 14.0, c.cy() - 17.0, bw, 34.0), "", label, Btn::Plain) { let name = it.name.clone(); acts.push(Box::new(move |_, s| s.dialog = Some(Dialog::classify(name)))); }
                ui.g.text(&num(it.total), rect(c.right() - bw - 160.0, c.y, 130.0, c.h), Text::new(14.0, th.ink).bold().right());
                ui.g.text(&it.name, rect(c.x + 66.0, c.y, c.w - bw - 240.0, c.h), Text::new(14.0, th.ink).bold());
            }
            y = r.bottom() + gap;
        }
        if !v.done.is_empty() { y = owned(ui, sc, &mut cx, acts, v, x, y, w, gap); }
        end = y + off - body.y + 24.0 + if st.selected.is_empty() { 0.0 } else { 60.0 };
    });
    ui.s.content.insert(last_h, end);
    // a jump from the index lands once the real position is known
    if sc.jump.is_some() && !cx.keys.iter().any(|k| Some(&k.0) == sc.jump.as_ref()) { sc.jump = None; }
    let rows: Vec<&(String, f32)> = cx.keys.iter().filter(|k| k.0.starts_with("row:")).collect();
    // arrow keys walk through the rows
    if !ui.typing() {
        let step = if ui.key(vk::DOWN) { 1 } else if ui.key(vk::UP) { -1 } else { 0 };
        if step != 0 && !rows.is_empty() {
            let at = rows.iter().position(|k| ui.is_focus(id(&k.0)));
            let n = match at { Some(a) => (a as i32 + step).clamp(0, rows.len() as i32 - 1) as usize, None => 0 };
            ui.s.focus = id(&rows[n].0);
            let top = rows[n].1 - cx.y0 - pad_top;
            ui.scroll_show(("list", &p.id), top - 60.0, top + 120.0 + pad_top, body.h);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn owned(ui: &mut Ui, sc: &mut Screen, cx: &mut Cx, acts: &mut Acts, v: &View, x: f32, mut y: f32, w: f32, gap: f32) -> f32 {
    let (st, th, lang) = (cx.st, ui.th, cx.st.lang());
    // searching or filtering for finished items always shows them
    let closed = st.set.owned_collapsed && st.search.is_empty() && st.set.status_filter != "done";
    let r = rect(x, y, w, 46.0);
    let a = ui.press(id("owned"), r);
    if ui.mc() { ui.panel(r, 0.0); ui.g.fill(r.inset(4.0), th.done_soft); } else { if th.glass() { ui.panel(r, 10.0); } ui.g.round(r, if th.glass() { 18.0 } else { 10.0 }, if a.hover { mix(th.done_soft, th.done | 0xff, 0.08) } else { th.done_soft }); }
    if a.focus { ui.g.stroke(r, 10.0, 2.0, th.accent); }
    ui.icon("owned", rect(r.x + 14.0, r.cy() - 11.0, 22.0, 22.0), th.done_ink);
    let text = format!("{} · {} {}", t(lang, "zoneOwned"), v.done_count, t(lang, "types"));
    let s = Text::new(15.0, th.done_ink).bold();
    let tw = ui.g.measure(&text, s);
    ui.g.text(&text, rect(r.x + 46.0, r.y, tw + 2.0, r.h), s);
    let mut ix = r.x + 60.0 + tw;
    for &i in v.done.iter().flat_map(|g| &g.items).take(8) { if ix + 24.0 > r.right() - 110.0 { break; } let it = &cx.p.items[i]; ui.item_icon(&it.key, &it.name, rect(ix, r.cy() - 11.0, 22.0, 22.0)); ix += 26.0; }
    ui.g.text(t(lang, if closed { "expand" } else { "collapse" }), rect(r.x, r.y, r.w - 16.0, r.h), Text::new(12.5, th.done_ink).bold().right());
    if a.clicked { acts.push(Box::new(|s, _| s.edit_settings(|s| s.owned_collapsed = !s.owned_collapsed))); }
    y = r.bottom() + gap;
    if !closed { for g in &v.done { y = group(ui, sc, cx, acts, g, x, y, w, true) + gap; } }
    y
}

fn row_height(ui: &Ui) -> f32 { ui.m(50.0, 58.0) }

#[allow(clippy::too_many_arguments)]
fn group(ui: &mut Ui, sc: &mut Screen, cx: &mut Cx, acts: &mut Acts, g: &ViewGroup, x: f32, y: f32, w: f32, done: bool) -> f32 {
    let (st, th, lang) = (cx.st, ui.th, cx.st.lang());
    let key = if done { format!("o-{}", g.key) } else { g.key.clone() };
    let grp = st.db.group(&g.group);
    let (name, sub) = grp.map_or((t(lang, "unclassified"), None), |x| group_name(x, lang));
    let closed = st.closed.contains(&key) && st.search.is_empty();
    let has_raw = g.items.iter().any(|&i| craftable(&st.db, &cx.p.items[i].key));
    let raw_open = !closed && has_raw && st.raw_open.contains(&key);
    cx.keys.push((key.clone(), y));
    if sc.jump.as_ref() == Some(&key) { sc.jump = None; ui.scroll_to(("list", &cx.p.id), y - cx.y0 - 4.0 - if th.glass() { ui.m(164.0, 182.0) } else { 0.0 }); }

    // header: wraps onto a second line when the farms do not fit
    let cnt = format!("{} {}/{} {} · {} {}", t(lang, "done"), g.done, g.types, t(lang, "types"), num(g.qty), t(lang, "blocks"));
    let cw = ui.g.measure(&cnt, Text::new(13.0, 0));
    let nw = ui.g.measure(name, Text::new(15.0, 0).bold());
    let sw = sub.map_or(0.0, |s| ui.g.measure(s, Text::new(13.0, 0)) + 10.0);
    let derived = grp.is_some_and(|x| x.derived);
    let mut tags: Vec<(String, &str, bool, Option<String>)> = vec![]; // text, icon, owned, farm to ask about
    if g.farmable && derived && g.farms.len() > 2 { tags.push((format!("{} · {}/{} farm", t(lang, "byRawMaterials"), g.owned_farms, g.farms.len()), "raw", g.owned_farms == g.farms.len(), None)); }
    else if g.farmable { for f in g.farms.iter().filter_map(|f| st.db.farm(f)) { let has = cx.map.is_some_and(|m| m.owns(&f.id)); tags.push((if has { format!("{} · {}", farm_name(f, lang), t(lang, "owned")) } else { farm_name(f, lang).into() }, if has { "owned" } else { "" }, has, Some(f.id.clone()))); } }
    else { tags.push((t(lang, "noFarm").into(), "nofarm", false, None)); }
    let how = grp.filter(|x| !g.farmable && !derived).and_then(|x| x.how_to.as_ref()).map(|h| if lang == Lang::En { h.en.as_str() } else { h.vi.as_str() }).filter(|h| !h.is_empty());
    let line = ui.m(42.0, 40.0);
    let right = cw + 24.0 + if has_raw { 40.0 } else { 0.0 };
    let tag_h = ui.m(24.0, 28.0);
    let first = x + 38.0 + nw + 10.0 + sw;
    let widths: Vec<f32> = tags.iter().map(|x| tag_width(ui, !x.1.is_empty(), &x.0)).collect();
    let how_w = how.map_or(0.0, |h| ui.g.measure(h, Text::new(13.0, 0)) + 8.0);
    let one = first + widths.iter().map(|w| w + 6.0).sum::<f32>() + how_w + right < x + w;
    let mut flow = if one { Flow::new(first, y + (line - tag_h) / 2.0, x + w - right - first, tag_h, 6.0) } else { Flow::new(x + 14.0, y + line - 2.0, w - 28.0, tag_h, 6.0) };
    let places: Vec<Rect> = widths.iter().map(|w| flow.next(*w)).collect();
    let how_r = how.map(|_| flow.next(how_w));
    let head_h = if one { line } else { flow.bottom() - y + 8.0 };

    // body height, animated open and shut
    let mut raw_h = 0.0;
    let raw = raw_open.then(|| {
        let (need, miss) = group_raw(&st.db, g.items.iter().map(|&i| &cx.p.items[i]));
        let chips: Vec<(String, String, String)> = need.clone().sorted().0.iter().map(|(k, n)| { let m = miss.get(k); (k.clone(), format!("{} {}", num(*n), item_name(&st.db, k, k, lang).0), format!("· {} {}{}", t(lang, "stillMissing"), num(m), approx_shulkers(m, st.db.stack(k)))) }).collect();
        (need, miss, chips)
    });
    let mut raw_places = vec![];
    if let Some((_, _, chips)) = &raw {
        let mut f = Flow::new(x + 14.0, 8.0, w - 28.0, ui.m(28.0, 32.0), 7.0);
        let lw = ui.g.measure(t(lang, "groupRaw"), Text::new(13.0, 0).bold()) + 50.0;
        raw_places.push(f.next(lw));
        for c in chips { let cw = chip_width(ui, &c.1, &c.2); raw_places.push(f.next(cw)); }
        raw_places.push(f.next(214.0));
        raw_h = f.bottom() + 8.0;
    }
    let raw_v = ui.spring(id(("raw-v", &key)), if raw_open { 1.0 } else { 0.0 }, false);
    let shut = ui.spring(id(("shut", &key)), if closed { 0.0 } else { 1.0 }, false).clamp(0.0, 1.0);
    let raw_h = raw_h * raw_v.clamp(0.0, 1.0);
    let heights: Vec<f32> = g.items.iter().map(|&i| row_total(ui, sc, cx, &cx.p.items[i], w)).collect();
    let full = raw_h + heights.iter().sum::<f32>();
    let total = head_h + full * shut;
    let r = rect(x, y, w, total);
    if !closed { let mut ry = y + head_h + raw_h; for (n, &i) in g.items.iter().enumerate() { cx.keys.push((format!("row:{}", cx.p.items[i].key), ry)); ry += heights[n]; } }
    if !ui.seen(r) { return y + total; }

    ui.panel(r, 10.0);
    // header, inner buttons first
    let c = rect(x, y, w, head_h);
    if has_raw {
        let b = rect(x + w - 46.0, y + (line - 28.0) / 2.0, 34.0, 28.0);
        if ui.button(("raw", &key), b, "raw", "", if raw_open { Btn::On } else { Btn::Plain }) { let k = key.clone(); acts.push(Box::new(move |s, _| { let was = s.closed.remove(&k); if !s.raw_open.remove(&k) || was { s.raw_open.insert(k); } s.rev += 1; })); }
        ui.tip(b, t(lang, "noteRaw"));
    }
    ui.g.text(&cnt, rect(x + w - right + 12.0, y, cw + 3.0, line), Text::new(13.0, th.muted));
    for ((text, icon, owned, farm), pr) in tags.iter().zip(places) {
        if let Some(f) = farm {
            let a = ui.press(id(("farm", &key, f)), pr);
            tag(ui, pr, icon, text, *owned, a.hover || a.focus);
            let note = cx.map.and_then(|m| m.farm_notes.get(f)).map(|n| format!("{n}\n")).unwrap_or_default();
            ui.tip(pr, &format!("{note}{}", t(lang, "noteFarmTag")));
            if a.clicked && cx.map.is_some() { let (f, has) = (f.clone(), *owned); acts.push(Box::new(move |s, sc| sc.dialog = Dialog::ask_farm(s, &f, has))); }
        } else {
            tag(ui, pr, icon, text, *owned, false);
            if g.farms.len() > 2 { let list: Vec<String> = g.farms.iter().map(|f| format!("{} {}", if cx.map.is_some_and(|m| m.owns(f)) { "✔" } else { "•" }, st.db.farm(f).map_or(f.as_str(), |f| farm_name(f, lang)))).collect(); ui.tip(pr, &list.join("\n")); }
        }
    }
    if let (Some(h), Some(hr)) = (how, how_r) { ui.g.text(h, hr, Text::new(13.0, th.muted)); }
    let a = ui.press(id(("group", &key)), c);
    if a.focus { ui.g.stroke(c, 10.0, 2.0, th.accent); }
    let turn = ui.spring(id(("turn", &key)), if closed { 0.0 } else { 90.0 }, true);
    ui.icon_turned("chevron", rect(x + 13.0, y + line / 2.0 - 8.0, 16.0, 16.0), th.muted, turn);
    ui.g.text(name, rect(x + 36.0, y, nw + 2.0, line), Text::new(15.0, th.ink).bold());
    if let Some(s) = sub { ui.g.text(s, rect(x + 46.0 + nw, y, sw, line), Text::new(13.0, th.muted)); }
    if a.clicked { let k = key.clone(); acts.push(Box::new(move |s, _| { if !s.closed.remove(&k) { s.closed.insert(k); } s.rev += 1; })); }
    if shut <= 0.001 { return y + total; }

    let inner = rect(x + ui.m(1.0, 4.0), y + head_h, w - ui.m(2.0, 8.0), total - head_h - ui.m(1.0, 4.0));
    ui.clip(inner, |ui| {
        let mut ry = y + head_h;
        ui.g.fill(rect(x, ry, w, 1.0), th.line);
        if let Some((need, miss, chips)) = &raw {
            let b = rect(x, ry + 1.0, w, raw_h - 1.0);
            ui.g.fill(b, th.panel2);
            let at = |r: &Rect| r.shift(0.0, ry);
            let l = at(&raw_places[0]);
            ui.icon("raw", rect(l.x, l.cy() - 8.0, 16.0, 16.0), th.accent_ink);
            ui.g.text(t(lang, "groupRaw"), rect(l.x + 23.0, l.y, l.w, l.h), Text::new(13.0, th.accent_ink).bold());
            ui.note(l.right() - 20.0, l.cy(), t(lang, "noteGroupRaw"));
            for (c, p) in chips.iter().zip(&raw_places[1..]) { chip(ui, at(p), &c.0, &c.1, &c.2); }
            let e = at(raw_places.last().unwrap());
            let q = if need.sum() == 0 { 1.0 } else { 1.0 - miss.sum() as f64 / need.sum() as f64 };
            ui.bar(("raw-bar", &key), rect(e.x + 4.0, e.cy() - 4.0, 150.0, ui.m(8.0, 12.0)), q);
            ui.g.text(&pct(q), rect(e.x + 162.0, e.y, 60.0, e.h), Text::new(13.0, th.muted));
            ry += raw_h;
        }
        for (n, &i) in g.items.iter().enumerate() {
            let rr = rect(x, ry, w, heights[n]);
            if ui.seen(rr) { row(ui, sc, cx, acts, &cx.p.items[i], rr, n + 1 == g.items.len()); }
            ry += heights[n];
        }
    });
    y + total
}

// ---------- one item ----------
struct PanelSize { h: f32, first: f32, raw: f32, wide: bool, rows: usize, via: f32, beside: bool }
/// Height of a row with its panel (partly) open and with any slide-out in progress.
fn row_total(ui: &mut Ui, sc: &Screen, cx: &Cx, it: &Item, w: f32) -> f32 {
    let open = cx.st.open.contains(&it.key);
    let v = ui.spring(id(("open", &it.key)), if open { 1.0 } else { 0.0 }, false).clamp(0.0, 1.0);
    let mut h = row_height(ui);
    if v > 0.0 { h += panel_size(ui, cx, it, w).h * v; }
    if let Some(t) = sc.leaving.get(&it.key) { ui.busy = true; h *= 1.0 - ((t.elapsed().as_secs_f32() / LEAVE - 0.45) / 0.55).clamp(0.0, 1.0); }
    if ui.anim && ui.mc() { h = h.round(); }
    h
}
fn cols(ui: &Ui, r: Rect) -> (f32, f32, f32, f32) {
    // name x, name width, end of the amount, end of the bar
    let nx = r.x + 92.0;
    let end = r.right() - 58.0;
    let qty = ui.m(124.0, 200.0);
    let nw = ui.m(272.0, 262.0).min(end - nx - qty - ui.m(120.0, 110.0)).max(110.0);
    (nx, nw, nx + nw + 12.0 + qty, end)
}

fn row(ui: &mut Ui, sc: &mut Screen, cx: &Cx, acts: &mut Acts, it: &Item, mut r: Rect, last: bool) {
    let (st, th, lang) = (cx.st, ui.th, cx.st.lang());
    let k = id(format!("row:{}", it.key));
    let rh = row_height(ui);
    let done = it.status == Status::Done;
    let leaving = sc.leaving.get(&it.key).map(|t| t.elapsed().as_secs_f32() / LEAVE);
    let picked = st.selected.contains(&it.key);
    let line = rect(r.x, r.y, r.w, rh.min(r.h));
    let full = r;
    let mut fade = 1.0;
    if let Some(t) = leaving { let e = (t / 0.7).clamp(0.0, 1.0); r = r.shift(60.0 * e * e, 0.0); fade = 1.0 - (e * 1.4 - 0.3).clamp(0.0, 1.0); }
    // panel first: its buttons are above the row
    if full.h > rh + 1.0 && leaving.is_none() {
        let pr = rect(full.x, full.y + rh, full.w, full.h - rh);
        ui.g.fill(full, th.col_soft);
        ui.clip(pr, |ui| panel(ui, sc, cx, acts, it, pr));
    }
    let (nx, nw, qx, end) = cols(ui, line);
    let hot = ui.hover(line);
    let warm = ui.spring(k ^ 25, if hot { 1.0 } else { 0.0 }, false);
    if picked { ui.g.fill(line, th.accent_soft); } else if full.h <= rh + 1.0 { ui.g.fill(line, alpha(th.panel2, if ui.mc() || th.glass() { 0.6 * warm } else { warm })); }
    // tick box
    let any = !st.selected.is_empty();
    let see = ui.spring(k ^ 21, if hot || any || ui.is_focus(k) { 1.0 } else { 0.0 }, false);
    let cb = rect(line.x + 12.0, line.cy() - ui.m(8.0, 10.0), ui.m(16.0, 20.0), ui.m(16.0, 20.0));
    let ticked = ui.checkbox(k ^ 22, cb, picked, see);
    ui.tip(cb.inset(-4.0), t(lang, "selectHint"));
    // finished?
    let db = rect(line.right() - 48.0, line.cy() - 17.0, 34.0, 34.0);
    let d = ui.press(k ^ 23, db);
    let on = done || leaving.is_some();
    done_button(ui, k, db, on, d);
    ui.tip(db, t(lang, "noteDone"));
    if d.clicked && leaving.is_none() {
        let key = it.key.clone();
        if !done && ui.anim && !ui.mc() { acts.push(Box::new(move |_, sc| { sc.leaving.insert(key, Instant::now()); })); } else { acts.push(Box::new(move |s, _| s.toggle_done(&key))); }
    }
    // note
    let (name, sub) = item_name(&st.db, &it.key, &it.name, lang);
    let note = cx.map.and_then(|m| m.item_notes.get(&it.key));
    let ns = Text::new(14.0, th.ink).bold();
    let tw = ui.g.measure(name, ns).min(nw - 24.0);
    let two = sub.is_some() || note.is_some();
    let ny = if two { line.y + rh / 2.0 - ui.m(20.0, 24.0) } else { line.y + (rh - 22.0) / 2.0 };
    if cx.map.is_some() && (hot || note.is_some() || ui.is_focus(k)) {
        let b = rect(nx + tw + 5.0, ny + 1.0, 20.0, 20.0);
        let a = ui.press(k ^ 24, b);
        ui.icon("note", b.inset(2.5), if a.hover { th.accent } else { th.muted });
        ui.tip(b, t(lang, "noteItemNote"));
        if a.clicked { let (map, key, title, text) = (cx.map.unwrap().id.clone(), it.key.clone(), name.to_string(), note.cloned().unwrap_or_default()); acts.push(Box::new(move |_, s| s.dialog = Some(Dialog::item_note(title, text, map, key)))); }
    }
    // the row itself
    let space = ui.is_focus(k) && ui.enabled && ui.key(vk::SPACE);
    let a = ui.press(k, line);
    if it.status != Status::None { ui.g.fill(rect(full.x, full.y, 3.0, full.h), if done { th.done } else { th.col }); }
    if !last { ui.g.fill(rect(full.x, full.bottom() - 1.0, full.w, 1.0), th.line); }
    if a.focus { ui.g.stroke(line.inset(1.0), 4.0, 2.0, th.accent); }

    let pop = ui.since_change(k ^ 26, it.collected);
    let dx = r.x - full.x;
    let ink = |c: Color| alpha(c, fade);
    // icon, squashed for a moment when the number changes
    let (mut sx, mut sy) = (1.0, 1.0);
    if let Some(t) = pop.filter(|t| *t < 0.5 && ui.anim) {
        ui.busy = true;
        if ui.mc() { let f = 1.0 - (t / 0.25).min(1.0); (sx, sy) = (1.0 - 0.5 * f, 1.0 + 0.5 * f); } else { let w = (t * 25.0).cos() * (-t * 9.0).exp() * 0.28; (sx, sy) = (1.0 + w, 1.0 - w); }
    }
    let grow = if ui.mc() { 1.0 } else { 1.0 + 0.08 * ui.spring(k ^ 27, if a.hover { 1.0 } else { 0.0 }, true) };
    ui.slot(&it.key, &it.name, rect(line.x + 40.0 + dx, line.cy() - 20.0, 40.0, 40.0).scaled(sx * grow, sy * grow), a.hover);
    if done { burst(ui, st, it, line.x + 60.0, line.cy()); }
    ui.g.text(name, rect(nx + dx, ny, tw + 2.0, 22.0), ns.color(ink(th.ink)));
    if two {
        let y2 = rect(nx + dx, ny + ui.m(19.0, 23.0), nw, 20.0);
        match note { Some(n) => ui.g.text(&format!("✎ {n}"), y2, Text::new(13.0, ink(th.accent_ink)).bold()), None => ui.g.text(sub.unwrap_or(""), y2, Text::new(13.0, ink(th.muted))) }
    }
    let q = format_qty(it.total, st.db.stack(&it.key));
    let qr = rect(nx + nw + dx, line.y, qx - nx - nw, rh);
    if q.is_empty() { ui.g.text(&num(it.total), qr, ns.color(ink(th.ink)).right()); }
    else { ui.g.text(&num(it.total), rect(qr.x, line.cy() - ui.m(20.0, 24.0), qr.w, 22.0), ns.color(ink(th.ink)).right()); ui.g.text(&q, rect(qr.x, line.cy() - ui.m(1.0, 1.0), qr.w, 20.0), Text::new(13.0, ink(th.muted)).right()); }
    if !done && leaving.is_none() && (it.collected > 0 || it.status == Status::Collecting) {
        let text = format!("{} · {}", num(it.collected), pct(it.ratio()));
        let s = Text::new(12.0, th.muted);
        let tw = ui.g.measure(&text, s);
        let bx = qx + 28.0;
        let bw = (end - bx - tw - 24.0).min(240.0);
        let h = ui.m(8.0, 12.0);
        let bw = if bw < 30.0 { 0.0 } else { bw };
        if bw > 0.0 { ui.bar(("row-bar", &it.key), rect(bx, line.cy() - h / 2.0, bw, h), it.ratio()); ui.g.text(&text, rect(bx + bw + 10.0, line.y, tw + 2.0, rh), s); }
        else { let bw = (end - bx - 14.0).max(20.0); ui.bar(("row-bar", &it.key), rect(bx, line.cy() - h / 2.0, bw, h), it.ratio()); }
    }

    let (key, ctrl, shift) = (it.key.clone(), ui.i.ctrl, ui.i.shift);
    if ticked || space || (a.clicked && (ctrl || shift)) {
        let order: Vec<String> = cx.keys.iter().filter_map(|k| k.0.strip_prefix("row:").map(String::from)).collect();
        acts.push(Box::new(move |s, sc| {
            let (from, to) = (sc.anchor.as_ref().and_then(|a| order.iter().position(|k| k == a)), order.iter().position(|k| *k == key));
            match (shift, from, to) {
                (true, Some(a), Some(b)) => for k in &order[a.min(b)..=a.max(b)] { if !s.selected.contains(k) { s.selected.push(k.clone()); } },
                _ => if !s.selected.contains(&key) { s.selected.push(key.clone()) } else { s.selected.retain(|k| *k != key) },
            }
            sc.anchor = Some(key);
            s.rev += 1;
        }));
    } else if a.clicked {
        acts.push(Box::new(move |s, sc| { if !s.open.remove(&key) { sc.focus_next = Some(id(("amount", &key))); s.open.insert(key); } s.rev += 1; }));
    }
}
fn done_button(ui: &mut Ui, k: Id, r: Rect, on: bool, a: Resp) {
    let th: &Theme = ui.th;
    if ui.mc() {
        ui.g.nine(if a.hover || on { "ui/mc/button_highlighted" } else { "ui/mc/button" }, r.shift(0.0, if a.held { 2.0 } else { 0.0 }), 3.0, 6.0);
        let i = r.inset(8.0).shift(0.0, if a.held { 2.0 } else { 0.0 });
        if on || a.hover { ui.icon("check", i, 0xffffffff); } else { ui.g.icon(crate::theme::icon_path("check"), i, 0x00000044, 0.0); }
        return;
    }
    let v = ui.spring(k ^ 31, if on { 1.0 } else { 0.0 }, true);
    let s = ui.spring(k ^ 32, if a.held { 0.8 } else if a.hover { 1.1 } else { 1.0 }, true);
    let b = r.inset(1.0).scaled(s, s);
    ui.g.round(b, 99.0, if th.glass() { 0xffffff0f } else { th.panel });
    ui.g.stroke(b, 99.0, 1.2, if a.hover { th.done } else { th.edge });
    if v > 0.02 { ui.g.round(b.scaled(v.min(1.15), v.min(1.15)), 99.0, th.done); }
    ui.g.icon(crate::theme::icon_path("check"), b.inset(8.0), if on { 0xffffffff } else if a.hover { th.done_ink } else { th.faint }, 0.0);
    if a.focus { ui.g.stroke(r.inset(-2.0), 99.0, 2.0, th.accent); }
}
/// Sparks from an item that has just been finished.
fn burst(ui: &mut Ui, st: &Store, it: &Item, x: f32, y: f32) {
    let Some(t) = st.just_done.as_ref().filter(|j| j.0 == it.key).map(|j| j.1.elapsed().as_secs_f32()).filter(|t| *t < 0.75 && ui.anim) else { return };
    ui.busy = true;
    let e = 1.0 - (1.0 - t / 0.75).powi(3);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4 - 1.2;
        let s = 5.0 * (1.0 - 0.6 * e);
        ui.g.fill(rect(x + a.cos() * 34.0 * e - s / 2.0, y + a.sin() * 34.0 * e - s / 2.0, s, s), alpha(if i % 2 == 0 { ui.th.done } else { ui.th.accent }, 1.0 - e));
    }
}

// ---------- the panel under an open row ----------
fn controls(ui: &mut Ui, cx: &Cx, it: &Item) -> Vec<(f32, String)> {
    let (stack, lang) = (cx.st.db.stack(&it.key), cx.st.lang());
    let mut v = vec![(0.0, format!("−{stack}")), (100.0, String::new()), (0.0, format!("+{stack}")), (0.0, t(lang, "shulkerBtn").to_string())];
    if it.missing() > 0 { v.push((0.0, format!("{} (+{})", t(lang, "fillAll"), num(it.missing())))); }
    for c in &mut v { if c.0 == 0.0 { c.0 = ui.btn_width("", &c.1); } }
    v
}
fn panel_size(ui: &mut Ui, cx: &Cx, it: &Item, w: f32) -> PanelSize {
    let room = w - 92.0 - 16.0;
    let first = ui.m(430.0, 540.0).min(room);
    let mut f = Flow::new(0.0, 0.0, first - 28.0, ui.m(32.0, 36.0), 6.0);
    for c in controls(ui, cx, it) { f.next(c.0); }
    let h1 = 12.0 + ui.m(32.0, 36.0) + 8.0 + 34.0 + 6.0 + ui.m(10.0, 14.0) + 10.0 + f.bottom() + 6.0 + 20.0 + 10.0;
    if !craftable(&cx.st.db, &it.key) { return PanelSize { h: h1 + 14.0, first, raw: 0.0, wide: false, rows: 0, via: 0.0, beside: false }; }
    let (need, mids) = raw_materials(&cx.st.db, &it.key, it.total);
    let lh = ui.m(27.0, 28.0);
    let left = room - first - 10.0;
    let beside = left >= ui.m(300.0, 400.0);
    let avail = if beside { left } else { room };
    let wide = need.0.len() > 4 && avail >= ui.m(560.0, 760.0);
    let rows = if wide { need.0.len().div_ceil(2) } else { need.0.len() };
    let raw = avail.min(if wide { ui.m(640.0, 860.0) } else { ui.m(400.0, 520.0) });
    let mut via = 0.0;
    if !mids.0.is_empty() {
        let mut f = Flow::new(0.0, 0.0, raw - 28.0, 24.0, 12.0);
        f.next(40.0);
        for (k, n) in mids.0.iter().take(6) { let s = format!("{} {}", num(*n), item_name(&cx.st.db, k, k, cx.st.lang()).0); let w = ui.g.measure(&s, Text::new(12.0, 0).bold()) + 22.0; f.next(w); }
        via = f.bottom() + 12.0;
    }
    let h2 = 12.0 + 26.0 + 24.0 + rows as f32 * lh + via + 12.0;
    PanelSize { h: if beside { h1.max(h2) } else { h1 + 10.0 + h2 } + 14.0, first, raw, wide, rows, via, beside }
}
fn sub_card(ui: &mut Ui, r: Rect) { if ui.mc() { ui.panel(r, 0.0); } else if ui.th.glass() { ui.g.round(r, 16.0, 0x0000002e); ui.g.stroke(r, 16.0, 1.0, 0xffffff1f); } else { ui.g.round(r, 10.0, ui.th.panel); ui.g.stroke(r, 10.0, 1.0, ui.th.line); } }

fn panel(ui: &mut Ui, sc: &mut Screen, cx: &Cx, acts: &mut Acts, it: &Item, r: Rect) {
    let (st, th, lang) = (cx.st, ui.th, cx.st.lang());
    let z = panel_size(ui, cx, it, r.w);
    let stack = st.db.stack(&it.key);
    let x = r.x + 92.0;
    let h1 = if z.beside || z.raw == 0.0 { z.h - 14.0 } else { z.h - 14.0 - 10.0 - (12.0 + 26.0 + 24.0 + z.rows as f32 * ui.m(27.0, 28.0) + z.via + 12.0) };
    let c = rect(x, r.y, z.first, h1);
    sub_card(ui, c);
    let i = rect(c.x + 14.0, c.y + 12.0, c.w - 28.0, c.h - 24.0);
    // status
    let all = [Status::None, Status::Collecting, Status::Done];
    let names = all.map(|s| t(lang, status_key(s)).to_string());
    let bh = ui.m(32.0, 36.0);
    if let Some(n) = ui.seg(("status", &it.key), i.x, i.y, bh, &names, all.iter().position(|s| *s == it.status).unwrap()) { let k = it.key.clone(); acts.push(Box::new(move |s, _| s.set_status(&[k], all[n]))); }
    let sw = ui.seg_width(&names);
    ui.note(i.x + sw + 10.0, i.y + bh / 2.0, t(lang, "noteStatus"));
    // number
    let mut y = i.y + bh + 8.0;
    let shown = ui.spring(id(("count", &it.key)), it.collected as f32, false).round().max(0.0) as u64;
    let shown = if shown.abs_diff(it.collected) < 2 { it.collected } else { shown };
    let big = Text::new(ui.m(22.0, 24.0), th.ink).bold();
    let text = num(shown);
    let bw = ui.g.measure(&text, big);
    ui.g.text(&text, rect(i.x, y, bw + 2.0, 34.0), big);
    ui.g.text(&format!("/ {}", num(it.total)), rect(i.x + bw + 9.0, y + 3.0, 200.0, 30.0), Text::new(15.0, th.muted));
    ui.g.text(&pct(it.ratio()), rect(i.x, y, i.w, 34.0), Text::new(17.0, th.accent_ink).bold().right());
    y += 40.0;
    ui.bar(("panel-bar", &it.key), rect(i.x, y, i.w, ui.m(10.0, 14.0)), it.ratio());
    y += ui.m(10.0, 14.0) + 10.0;
    // amount
    let mut f = Flow::new(i.x, y, i.w, bh, 6.0);
    let set = |n: u64, acts: &mut Acts| { let k = it.key.clone(); acts.push(Box::new(move |s, _| s.set_collected(&k, n))); };
    for (n, (w, label)) in controls(ui, cx, it).into_iter().enumerate() {
        let b = f.next(w);
        if n == 1 {
            let fid = id(("amount", &it.key));
            let mut text = sc.draft.as_ref().filter(|d| d.0 == fid).map_or(it.collected.to_string(), |d| d.2.clone());
            let focused = ui.enabled && ui.is_focus(fid);
            ui.field_frame(b, focused);
            let ts = ui.field_text().bold();
            let e = ui.edit(fid, rect(b.x + 11.0, b.y, b.w - 22.0, b.h), &mut text, "0", ts);
            if e.changed { text.retain(|c| c.is_ascii_digit()); text.truncate(12); sc.draft = Some((fid, it.key.clone(), text)); }
            if e.enter { acts.push(Box::new(|s, sc| sc.commit(s))); }
            if e.esc { let k = it.key.clone(); acts.push(Box::new(move |s, sc| { sc.commit(s); s.open.remove(&k); sc.focus_next = Some(id(format!("row:{k}"))); s.rev += 1; })); }
            if e.up != 0 { let d = e.up as i64 * if ui.i.shift { stack as i64 } else { 1 }; let k = it.key.clone(); acts.push(Box::new(move |s, sc| { sc.commit(s); let now = s.current().and_then(|p| p.items.iter().find(|i| i.key == k)).map_or(0, |i| i.collected); s.set_collected(&k, now.saturating_add_signed(d)); })); }
            continue;
        }
        let fill = n == 4;
        if ui.button(("ctl", n, &it.key), b, "", &label, if fill { Btn::On } else { Btn::Plain }) { set(match n { 0 => it.collected.saturating_sub(stack), 2 => it.collected + stack, 3 => it.collected + 27 * stack, _ => it.total }, acts); }
        if fill { ui.tip(b, t(lang, "noteFill")); }
    }
    let miss = it.missing();
    ui.g.text(&format!("{} {}{}", t(lang, "stillMissing"), num(miss), approx_shulkers(miss, stack).replace(" ≈", " · ≈")), rect(i.x, f.bottom() + 6.0, i.w, 20.0), Text::new(12.0, th.muted));
    if z.raw > 0.0 {
        let c = if z.beside { rect(x + z.first + 10.0, r.y, z.raw, z.h - 14.0) } else { rect(x, c.bottom() + 10.0, z.raw, z.h - 14.0 - h1 - 10.0) };
        sub_card(ui, c);
        raw_table(ui, st, it, rect(c.x + 14.0, c.y + 12.0, c.w - 28.0, c.h - 24.0), z.wide, z.rows);
    }
}
/// Base materials: what is needed and what is still missing, then the steps in between.
pub fn raw_table(ui: &mut Ui, st: &Store, it: &Item, r: Rect, wide: bool, rows: usize) {
    let (th, lang) = (ui.th, st.lang());
    ui.icon("raw", rect(r.x, r.y + 3.0, 16.0, 16.0), th.muted);
    let s = Text::new(13.0, th.muted).bold();
    let tw = ui.g.measure(t(lang, "rawMaterials"), s);
    ui.g.text(t(lang, "rawMaterials"), rect(r.x + 23.0, r.y, tw + 2.0, 22.0), s);
    ui.note(r.x + 32.0 + tw, r.y + 11.0, t(lang, "noteRawTable"));
    let (need, mids) = raw_materials(&st.db, &it.key, it.total);
    let miss = raw_materials(&st.db, &it.key, it.missing()).0;
    let need = need.sorted();
    let (y, lh) = (r.y + 26.0, ui.m(27.0, 28.0));
    let sides = if wide { 2 } else { 1 };
    let cw = (r.w - 22.0 * (sides - 1) as f32) / sides as f32;
    let (c2, c3) = (ui.m(74.0, 96.0), ui.m(84.0, 120.0));
    for side in 0..sides {
        let x = r.x + side as f32 * (cw + 22.0);
        let h = Text::new(12.0, th.muted).bold();
        ui.g.text(t(lang, "material"), rect(x, y, cw - c2 - c3, 20.0), h);
        ui.g.text(t(lang, "need"), rect(x + cw - c2 - c3, y, c2, 20.0), h.right());
        ui.g.text(cap(t(lang, "stillMissing")).as_str(), rect(x + cw - c3, y, c3, 20.0), h.right());
        ui.g.fill(rect(x, y + 21.0, cw, 1.0), th.line);
        for (n, (k, q)) in need.0.iter().skip(side * rows).take(rows).enumerate() {
            let c = rect(x, y + 24.0 + n as f32 * lh, cw, lh);
            let name = item_name(&st.db, k, k, lang).0;
            ui.item_icon(k, name, rect(c.x, c.cy() - 10.0, 20.0, 20.0));
            ui.g.text(name, rect(c.x + 27.0, c.y, c.w - c2 - c3 - 30.0, c.h), Text::new(13.0, th.ink).bold());
            ui.g.text(&num(*q), rect(c.right() - c2 - c3, c.y, c2, c.h), Text::new(14.0, th.ink).bold().right());
            let m = miss.get(k);
            ui.g.text(&if m > 0 { num(m) } else { "✔".into() }, rect(c.right() - c3, c.y, c3, c.h), Text::new(14.0, if m > 0 { th.ink } else { th.done_ink }).bold().right());
        }
    }
    if !mids.0.is_empty() {
        let y = y + 24.0 + rows as f32 * lh + 6.0;
        ui.g.fill(rect(r.x, y, r.w, 1.0), th.line);
        let mut f = Flow::new(r.x, y + 6.0, r.w, 24.0, 12.0);
        let l = f.next(40.0);
        ui.g.text(&format!("{}:", t(lang, "via")), rect(l.x, l.y, 60.0, l.h), Text::new(12.0, th.muted).bold());
        for (k, n) in mids.0.iter().take(6) {
            let s = format!("{} {}", num(*n), item_name(&st.db, k, k, lang).0);
            let ts = Text::new(12.0, th.ink).bold();
            let w = ui.g.measure(&s, ts) + 22.0;
            let c = f.next(w);
            ui.item_icon(k, &s, rect(c.x, c.cy() - 8.0, 16.0, 16.0));
            ui.g.text(&s, rect(c.x + 21.0, c.y, c.w, c.h), ts);
        }
    }
}
fn cap(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }
