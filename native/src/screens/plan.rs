//! Which farms are worth building, and what each farm is needed for.
use super::*;

pub fn draw(ui: &mut Ui, st: &Store, sc: &mut Screen, main: Rect, acts: &mut Acts) {
    let (th, lang) = (ui.th, st.lang());
    let cur = st.current().map(|p| p.map_id.clone());
    let Some(at) = st.maps.iter().position(|m| Some(&m.id) == st.selected_map.as_ref()).or(st.maps.iter().position(|m| Some(&m.id) == cur.as_ref())).or(if st.maps.is_empty() { None } else { Some(0) }) else { return };
    let map = &st.maps[at];
    let plans = sc.plan(st, map);
    let suggest: Vec<&Plan> = plans.iter().filter(|p| !p.owned).take(12).collect();
    let mut by_farm: Vec<&Plan> = plans.iter().collect();
    by_farm.sort_by_key(|p| !p.owned);
    let key = id(("plan-h", &map.id));
    let content = ui.s.content.get(&key).copied().unwrap_or(1e5);
    let off = ui.scroll(("plan", &map.id), main, content, 0.0);
    let (x, w) = (main.x + 24.0, main.w - 52.0);
    let mut end = 0.0;
    ui.clip(main, |ui| {
        let mut y = main.y + 18.0 - off;
        let h = ui.m(36.0, 38.0);
        let s = Text::new(14.0, th.muted).bold();
        let tw = ui.g.measure(t(lang, "map"), s);
        ui.g.text(t(lang, "map"), rect(x, y, tw + 2.0, h), s);
        let names: Vec<String> = st.maps.iter().map(|m| m.name.clone()).collect();
        if ui.seg_width(&names) < w - tw - 20.0 { if let Some(n) = ui.seg("plan-map", x + tw + 12.0, y, h, &names, at) { let m = st.maps[n].id.clone(); acts.push(Box::new(move |s, _| s.selected_map = Some(m))); } }
        else if let Some(n) = ui.dropdown("plan-map-d", rect(x + tw + 12.0, y, 320.0, h), &names, at) { let m = st.maps[n].id.clone(); acts.push(Box::new(move |s, _| s.selected_map = Some(m))); }
        y += h + 16.0;
        if plans.is_empty() { let r = rect(x, y, w, 60.0); ui.panel(r, 10.0); ui.g.text(t(lang, "planEmpty"), r.inset(16.0), Text::new(14.0, th.muted)); y += 76.0; }
        if !suggest.is_empty() {
            let rh = ui.m(58.0, 64.0);
            let r = rect(x, y, w, 76.0 + suggest.len() as f32 * (rh + 6.0) + 10.0);
            ui.panel(r, 10.0);
            card_title(ui, rect(x + 16.0, y + 12.0, w - 32.0, 26.0), "build", t(lang, "planSuggest"), t(lang, "notePlan"));
            ui.g.text(t(lang, "planSuggestHint"), rect(x + 16.0, y + 42.0, w - 32.0, 22.0), Text::new(13.0, th.muted));
            let mut ry = y + 74.0;
            for (n, p) in suggest.iter().enumerate() {
                let c = rect(x + 14.0, ry, w - 28.0, rh);
                ry += rh + 6.0;
                if !ui.seen(c) { continue; }
                let v = ui.spring(id(("sug", n)), if ui.hover(c) { 1.0 } else { 0.0 }, true);
                ui.g.round(c, 10.0, th.panel2);
                let c = c.shift(3.0 * v, 0.0);
                ui.g.text(&(n + 1).to_string(), rect(c.x + 6.0, c.y, 34.0, c.h), Text::new(17.0, th.accent_ink).bold().center());
                let f = st.db.farm(&p.farm);
                let icon = p.raw.0.first().map_or("barrier", |x| x.0.as_str());
                ui.slot(icon, f.map_or("?", |f| &f.en), rect(c.x + 46.0, c.cy() - 20.0, 40.0, 40.0), false);
                let label = t(lang, "markOwned");
                let bw = ui.btn_width("", label);
                if ui.button(("own", &p.farm), rect(c.right() - bw - 10.0, c.cy() - 17.0, bw, 34.0), "", label, Btn::Plain) { let (m, f) = (map.id.clone(), p.farm.clone()); acts.push(Box::new(move |s, _| s.toggle_farm(&m, &f))); }
                let bar = ui.m(160.0, 110.0);
                ui.bar(("sug-bar", &p.farm), rect(c.right() - bw - bar - 30.0, c.cy() - ui.m(4.0, 6.0), bar, ui.m(8.0, 12.0)), p.units as f64 / suggest[0].units as f64);
                let tw = c.w - 96.0 - bw - bar - 44.0;
                ui.g.text(f.map_or(p.farm.as_str(), |f| farm_name(f, lang)), rect(c.x + 98.0, c.cy() - ui.m(21.0, 25.0), tw, 22.0), Text::new(14.0, th.ink).bold());
                ui.g.text(&facts(lang, p), rect(c.x + 98.0, c.cy() + ui.m(0.0, 1.0), tw, 20.0), Text::new(12.5, th.muted));
            }
            y = r.bottom() + 18.0;
        }
        if !by_farm.is_empty() { caption(ui, rect(x, y, w, 24.0), "plan", t(lang, "planByFarm"), t(lang, "notePlanFarm")); y += 36.0; }
        for p in by_farm { y = farm(ui, st, sc, acts, map, p, x, y, w) + 12.0; }
        end = y + off - main.y + 16.0;
    });
    ui.s.content.insert(key, end);
}
fn facts(lang: Lang, p: &Plan) -> String { format!("{} {} · {} {} · {} {}", num(p.units), t(lang, "units"), p.items.len(), t(lang, "types"), p.projects.len(), t(lang, "buildsN")) }

#[allow(clippy::too_many_arguments)]
fn farm(ui: &mut Ui, st: &Store, sc: &mut Screen, acts: &mut Acts, map: &GameMap, p: &Plan, x: f32, y: f32, w: f32) -> f32 {
    let (th, lang) = (ui.th, st.lang());
    let open = sc.plan_open.contains(&p.farm);
    let v = ui.spring(id(("plan-open", &p.farm)), if open { 1.0 } else { 0.0 }, false).clamp(0.0, 1.0);
    let line = ui.m(42.0, 46.0);
    let mut f = Flow::new(x + 14.0, y + line + 8.0, w - 28.0, ui.m(28.0, 32.0), 7.0);
    let chips: Vec<(Rect, &String, String, String)> = p.raw.0.iter().map(|(k, n)| { let text = format!("{} {}", num(*n), item_name(&st.db, k, k, lang).0); let small = approx_shulkers(*n, st.db.stack(k)).trim().to_string(); let cw = chip_width(ui, &text, &small); (f.next(cw), k, text, small) }).collect();
    let head = f.bottom() + 9.0 - y;
    let rh = ui.m(52.0, 58.0);
    let body = 52.0 + p.items.len() as f32 * rh;
    let r = rect(x, y, w, head + body * v);
    if !ui.seen(r) { return r.bottom(); }
    ui.panel(r, 10.0);
    let c = rect(x, y, w, line);
    let a = ui.press(id(("plan-farm", &p.farm)), c);
    let turn = ui.spring(id(("plan-turn", &p.farm)), if open { 90.0 } else { 0.0 }, true);
    ui.icon_turned("chevron", rect(x + 13.0, c.cy() - 8.0, 16.0, 16.0), th.muted, turn);
    let name = st.db.farm(&p.farm).map_or(p.farm.as_str(), |f| farm_name(f, lang));
    let s = Text::new(15.0, th.ink).bold();
    let nw = ui.g.measure(name, s);
    ui.g.text(name, rect(x + 36.0, y, nw + 2.0, line), s);
    let label = t(lang, if p.owned { "ownedFarm" } else { "notOwnedFarm" });
    let th_ = ui.m(24.0, 28.0);
    let tw = tag_width(ui, p.owned, label);
    let tr = rect(x + 46.0 + nw, c.cy() - th_ / 2.0, tw, th_);
    tag(ui, tr, if p.owned { "owned" } else { "" }, label, p.owned, false);
    let info = facts(lang, p);
    let iw = ui.g.measure(&info, Text::new(13.0, 0));
    let note = map.farm_notes.get(&p.farm);
    if let Some(n) = note { let nx = tr.right() + 12.0; ui.icon("location", rect(nx, c.cy() - 7.0, 14.0, 14.0), th.muted); ui.g.text(n, rect(nx + 20.0, y, (x + w - iw - 30.0 - nx - 20.0).max(0.0), line), Text::new(13.0, th.muted)); }
    ui.g.text(&info, rect(x, y, w - 14.0, line), Text::new(13.0, th.muted).right());
    if a.focus { ui.g.stroke(c, 10.0, 2.0, th.accent); }
    if a.clicked { let k = p.farm.clone(); acts.push(Box::new(move |_, sc| { if !sc.plan_open.remove(&k) { sc.plan_open.insert(k); } })); }
    ui.g.fill(rect(x + 1.0, y + line, w - 2.0, (head - line).max(0.0)), alpha(th.panel2, 0.7));
    for (c, k, text, small) in &chips { chip(ui, *c, k, text, small); }
    if v > 0.001 {
        ui.clip(rect(x, y + head, w, body * v), |ui| {
            let mut ry = y + head;
            note_field(ui, st, sc, map, &p.farm, rect(x + 14.0, ry + 8.0, w - 28.0, 36.0));
            ry += 52.0;
            for (n, it) in p.items.iter().enumerate() {
                let c = rect(x, ry + n as f32 * rh, w, rh);
                if !ui.seen(c) { continue; }
                ui.g.fill(rect(c.x, c.y, c.w, 1.0), th.line);
                let a = ui.press(id(("plan-item", &p.farm, n)), c);
                if a.hover || a.focus { ui.g.fill(c.inset(1.0), th.panel2); }
                ui.slot(&it.key, &it.name, rect(c.x + 14.0, c.cy() - 20.0, 40.0, 40.0), a.hover);
                ui.g.text(item_name(&st.db, &it.key, &it.name, lang).0, rect(c.x + 66.0, c.cy() - ui.m(20.0, 24.0), c.w - 230.0, 22.0), Text::new(14.0, th.ink).bold());
                ui.g.text(&it.project_name, rect(c.x + 66.0, c.cy(), c.w - 230.0, 20.0), Text::new(12.5, th.muted));
                ui.g.text(&num(it.missing), rect(c.right() - 164.0, c.cy() - ui.m(20.0, 24.0), 150.0, 22.0), Text::new(14.0, th.ink).bold().right());
                ui.g.text(t(lang, "stillMissing"), rect(c.right() - 164.0, c.cy(), 150.0, 20.0), Text::new(12.5, th.muted).right());
                if a.clicked { let k = it.project.clone(); acts.push(Box::new(move |s, _| s.select_project(&k))); }
            }
        });
    }
    r.bottom()
}
/// "Where is the farm?", saved per map.
pub fn note_field(ui: &mut Ui, st: &Store, sc: &mut Screen, map: &GameMap, farm: &str, r: Rect) {
    let k = id(("farm-note", &map.id, farm));
    let mut text = sc.note_draft.as_ref().filter(|d| d.0 == k).map_or_else(|| map.farm_notes.get(farm).cloned().unwrap_or_default(), |d| d.3.clone());
    let f = ui.enabled && ui.is_focus(k);
    ui.field_frame(r, f);
    ui.icon("location", rect(r.x + 9.0, r.cy() - 7.0, 14.0, 14.0), if ui.mc() { 0xffffffff } else { ui.th.muted });
    let s = Text::new(13.0, ui.field_text().color);
    let e = ui.edit(k, rect(r.x + 30.0, r.y, r.w - 40.0, r.h), &mut text, t(st.lang(), "farmNotePh"), s);
    if e.changed { sc.note_draft = Some((k, map.id.clone(), farm.into(), text)); }
    if e.enter || e.esc { ui.unfocus(); ui.busy = true; }
}
