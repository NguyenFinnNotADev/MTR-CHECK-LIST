//! Maps and the farms that stand on them.
use super::*;

pub fn draw(ui: &mut Ui, st: &Store, sc: &mut Screen, main: Rect, acts: &mut Acts) {
    let (th, lang) = (ui.th, st.lang());
    let Some(map) = st.maps.iter().find(|m| Some(&m.id) == st.selected_map.as_ref()).or(st.maps.first()) else { return };
    let lw = ui.m(260.0, 290.0);
    let (x, top) = (main.x + 22.0, main.y + 18.0);

    // ---------- maps ----------
    let rh = ui.m(42.0, 46.0);
    let lh = (60.0 + st.maps.len() as f32 * (rh + 6.0) + 50.0).min(main.h - 36.0);
    let l = rect(x, top, lw, lh);
    ui.panel(l, 10.0);
    card_title(ui, rect(l.x + 16.0, l.y + 12.0, lw - 32.0, 26.0), "", t(lang, "maps"), t(lang, "noteMaps"));
    let view = rect(l.x + 8.0, l.y + 50.0, lw - 16.0, lh - 106.0);
    let off = ui.scroll("maps", view, st.maps.len() as f32 * (rh + 6.0), 0.0);
    ui.clip(view, |ui| for (n, m) in st.maps.iter().enumerate() {
        let c = rect(l.x + 14.0, view.y + n as f32 * (rh + 6.0) - off, lw - 28.0, rh);
        if !ui.seen(c) { continue; }
        let on = m.id == map.id;
        ui.g.round(c, 9.0, if on { th.accent_soft } else { th.panel2 });
        ui.g.stroke(c, 9.0, ui.m(1.0, 2.0), if on { th.accent } else { th.line });
        let mut bx = c.right() - 8.0;
        for (icon, key, show) in [("delete", "deleteMap", st.maps.len() > 1), ("rename", "rename", true)] {
            if !show { continue; }
            bx -= 28.0;
            let b = rect(bx, c.cy() - 14.0, 28.0, 28.0);
            let a = ui.press(id((icon, &m.id)), b);
            if a.hover || a.focus { ui.g.round(b, 7.0, th.accent_soft); }
            ui.icon(icon, b.inset(6.0), if a.hover { th.accent_ink } else { th.muted });
            ui.tip(b, t(lang, key));
            if a.clicked { let (k, name, del) = (m.id.clone(), m.name.clone(), icon == "delete"); acts.push(Box::new(move |s, sc| { s.selected_map = Some(k.clone()); sc.dialog = Some(if del { Dialog::DeleteMap { id: k, to: 0 } } else { Dialog::prompt("rename", name, dialogs::Do::RenameMap(k)) }); })); }
        }
        let count = st.projects.iter().filter(|p| p.map_id == m.id).count().to_string();
        ui.g.text(&count, rect(bx - 34.0, c.y, 28.0, c.h), Text::new(13.0, th.muted).right());
        ui.g.text(&m.name, rect(c.x + 12.0, c.y, bx - 44.0 - c.x, c.h), Text::new(14.0, if on { th.accent_ink } else { th.ink }).bold());
        let a = ui.press(id(("map", &m.id)), c);
        if a.focus { ui.g.stroke(c, 9.0, 2.0, th.accent); }
        if a.clicked { let k = m.id.clone(); acts.push(Box::new(move |s, sc| { sc.leave(s); s.selected_map = Some(k); })); }
    });
    if ui.button("add-map", rect(l.x + 14.0, l.bottom() - 48.0, lw - 28.0, 36.0), "", t(lang, "addMap"), Btn::Plain) { acts.push(Box::new(|_, sc| sc.dialog = Some(Dialog::prompt("addMap", String::new(), dialogs::Do::AddMap)))); }

    // ---------- farms ----------
    let r = rect(l.right() + 18.0, top, main.right() - l.right() - 42.0, main.h - 36.0);
    ui.panel(r, 10.0);
    let i = rect(r.x + 18.0, r.y + 12.0, r.w - 36.0, r.h - 16.0);
    card_title(ui, rect(i.x, i.y, i.w, 26.0), "", &format!("{} · {}", t(lang, "farmsOn"), map.name), t(lang, "noteFarms"));
    ui.g.text(&format!("{} ({}/{})", t(lang, "farmHint"), map.owned_farms.len(), st.db.farms.len()), rect(i.x, i.y + 30.0, i.w, 22.0), Text::new(13.0, th.muted));
    let (ty, h) = (i.y + 62.0, ui.m(36.0, 38.0));
    let names = ["all", "ownedFarm", "notOwnedFarm"].map(|k| t(lang, k).to_string());
    let room = (i.w - 8.0 - ui.seg_width(&names)).clamp(h, 300.0);
    let w = ui.search("farm-search", i.x, ty, h, room, &mut sc.farm_query, t(lang, "searchFarm"));
    if ui.enabled && ui.i.ctrl && ui.key(0x46) { ui.focus("farm-search"); ui.busy = true; }
    if let Some(n) = ui.seg("farm-show", i.x + w + 8.0, ty, h, &names, sc.farm_show) { sc.farm_show = n; ui.busy = true; }
    let need: HashSet<String> = sc.plan(st, map).iter().map(|p| p.farm.clone()).collect();
    let q = fold(&sc.farm_query);
    let serves = |f: &Farm| st.db.groups.iter().filter(|g| g.farms.contains(&f.id)).map(|g| if lang == Lang::En { g.en.as_str() } else { g.vi.as_str() }).collect::<Vec<_>>();
    let shown: Vec<(&Farm, Vec<&str>)> = st.db.farms.iter().map(|f| (f, serves(f))).filter(|(f, s)| (sc.farm_show == 0 || map.owns(&f.id) == (sc.farm_show == 1)) && (q.is_empty() || [f.en.as_str(), f.vi.as_str()].iter().chain(s).any(|x| fold(x).contains(&q)))).collect();
    let view = rect(i.x - 6.0, ty + h + 10.0, i.w + 14.0, r.bottom() - ty - h - 18.0);
    let key = id(("farms-h", &map.id));
    let content = ui.content_height(key);
    let off = ui.scroll(("farms", &map.id), view, content, 0.0);
    let mut end = 0.0;
    ui.clip(view, |ui| {
        let mut y = view.y + 2.0 - off;
        if shown.is_empty() { ui.g.text(t(lang, "noFarmMatch"), rect(i.x, y + 10.0, i.w, 30.0), Text::new(14.0, th.muted)); }
        let min = ui.m(300.0, 380.0);
        let n = ((i.w - 8.0) / min).floor().max(1.0) as usize;
        let cw = (i.w - 10.0 - 8.0 * (n - 1) as f32) / n as f32;
        for (title, note, wanted) in [("farmsNeeded", "noteFarmsNeeded", true), ("farmsOther", "", false)] {
            let list: Vec<&(&Farm, Vec<&str>)> = shown.iter().filter(|f| need.contains(&f.0.id) == wanted).collect();
            if list.is_empty() { continue; }
            caption(ui, rect(i.x, y + 4.0, i.w - 10.0, 24.0), "", &format!("{} · {}", t(lang, title), list.len()), if note.is_empty() { "" } else { t(lang, note) });
            y += 36.0;
            for line in list.chunks(n) {
                // a ticked farm grows to make room for its note
                let hs: Vec<f32> = line.iter().map(|f| ui.m(54.0, 60.0) + ui.spring(id(("farm-open", &map.id, &f.0.id)), if map.owns(&f.0.id) { 1.0 } else { 0.0 }, false).clamp(0.0, 1.0) * 40.0).collect();
                let lh = hs.iter().fold(0f32, |a, b| a.max(*b));
                for (k, (f, s)) in line.iter().enumerate() { let c = rect(i.x + k as f32 * (cw + 8.0), y, cw, lh); if ui.seen(c) { farm(ui, st, sc, acts, map, f, s, c); } }
                y += lh + 7.0;
            }
            y += 6.0;
        }
        end = y + off - view.y + 10.0;
    });
    ui.set_content_height(key, end);
}

#[allow(clippy::too_many_arguments)]
fn farm(ui: &mut Ui, st: &Store, sc: &mut Screen, acts: &mut Acts, map: &GameMap, f: &Farm, serves: &[&str], c: Rect) {
    let (th, lang, on) = (ui.th, st.lang(), map.owns(&f.id));
    let v = ui.spring(id(("farm-on", &map.id, &f.id)), if on { 1.0 } else { 0.0 }, false).clamp(0.0, 1.0);
    ui.g.round(c, 10.0, if on { th.done_soft } else if ui.mc() { th.panel } else { alpha(th.panel, if th.glass() { 0.5 } else { 1.0 }) });
    ui.g.stroke(c, 10.0, ui.m(1.0, 2.0), mix(th.line, th.done, v));
    let top = ui.m(54.0, 60.0);
    if on && c.h > top + 30.0 { note_box(ui, st, sc, map, f, rect(c.x + 88.0, c.bottom() - 42.0, c.w - 98.0, 34.0)); }
    let k = id(("farm", &map.id, &f.id));
    let a = ui.press(k, c);
    let d = ui.m(18.0, 20.0);
    ui.check_mark(k, rect(c.x + 12.0, c.y + (top - d) / 2.0, d, d), on, a.hover, 1.0);
    let icon = f.produces.iter().find(|p| st.db.items.contains_key(*p)).map(String::as_str).or_else(|| st.db.groups.iter().find(|g| g.farms.contains(&f.id)).and_then(|g| g.base.first()).map(String::as_str)).unwrap_or("barrier");
    ui.slot(icon, &f.en, rect(c.x + 42.0, c.y + (top - 36.0) / 2.0, 36.0, 36.0), a.hover);
    let tx = c.x + 88.0;
    let tw = c.right() - tx - 8.0;
    let two = !serves.is_empty();
    ui.g.text(farm_name(f, lang), rect(tx, c.y + if two { ui.m(6.0, 6.0) } else { (top - 22.0) / 2.0 }, tw, 22.0), Text::new(14.0, th.ink).bold());
    if two {
        let text = format!("{}: {}{}", t(lang, "serves"), serves[..serves.len().min(4)].join(", "), if serves.len() > 4 { "…" } else { "" });
        ui.g.text(&text, rect(tx, c.y + ui.m(27.0, 30.0), tw, 20.0), Text::new(12.5, th.muted));
    }
    if a.focus { ui.g.stroke(c, 10.0, 2.0, th.accent); }
    if a.clicked { let (m, f) = (map.id.clone(), f.id.clone()); acts.push(Box::new(move |s, sc| { sc.leave(s); s.toggle_farm(&m, &f); })); }
}
fn note_box(ui: &mut Ui, st: &Store, sc: &mut Screen, map: &GameMap, f: &Farm, r: Rect) { plan::note_field(ui, st, sc, map, &f.id, r); }
