//! Everything that asks a question in the middle of the window.
use super::*;

pub enum Do { DeleteProject(String), Reset(String), RenameProject(String), ImportBackup(String), RenameMap(String), AddMap, ToggleFarm(String, String), ItemNote(String, String) }
pub enum Dialog {
    Import { schematic: String, rows: Vec<(String, u64)>, name: String, map: usize, new_map: String, archived: Option<String> },
    Confirm { text: String, yes: &'static str, safe: bool, act: Do },
    Prompt { title: String, text: String, may_be_empty: bool, act: Do },
    DeleteMap { id: String, to: usize },
    MoveProject,
    History,
    Classify { raw: String, group: usize, new_group: String, farms: Vec<String>, how: String, vi: String, stack: usize },
}
impl Dialog {
    pub fn confirm(text: &'static str, yes: &'static str, act: Do) -> Dialog { Dialog::Confirm { text: text.into(), yes, safe: false, act } }
    pub fn prompt(title: &str, text: String, act: Do) -> Dialog { Dialog::Prompt { title: title.into(), text, may_be_empty: false, act } }
    pub fn item_note(item: String, text: String, map: String, key: String) -> Dialog { Dialog::Prompt { title: format!("\u{1}{item}"), text, may_be_empty: true, act: Do::ItemNote(map, key) } }
    pub fn classify(raw: String) -> Dialog { Dialog::Classify { raw, group: 0, new_group: String::new(), farms: vec![], how: String::new(), vi: String::new(), stack: 0 } }
    /// `text` keys are looked up when drawn; this one is a whole sentence.
    pub fn ask_farm(st: &Store, farm: &str, has: bool) -> Option<Dialog> {
        let (p, lang) = (st.current()?, st.lang());
        let m = st.map_of(p)?;
        let name = st.db.farm(farm).map_or(farm, |f| farm_name(f, lang));
        let text = format!("{name}: {} {}.", t(lang, if has { "farmAskNotOwned" } else { "farmAskOwned" }), m.name);
        Some(Dialog::Confirm { text, yes: if has { "unmarkOwned" } else { "markOwned" }, safe: true, act: Do::ToggleFarm(m.id.clone(), farm.into()) })
    }
}
fn run(act: Do, text: String, st: &mut Store, sc: &mut Screen) {
    match act {
        Do::DeleteProject(id) => st.delete_project(&id),
        Do::Reset(id) => st.reset_project(&id),
        Do::RenameProject(id) => st.rename_project(&id, &text),
        Do::ImportBackup(json) => { let r = st.import_backup(&json); sc.backup_done(r.err()); }
        Do::RenameMap(id) => st.rename_map(&id, &text),
        Do::AddMap => { st.add_map(&text); }
        Do::ToggleFarm(m, f) => st.toggle_farm(&m, &f),
        Do::ItemNote(m, k) => st.set_note(&m, false, &k, &text),
    }
}

pub fn draw(ui: &mut Ui, st: &Store, sc: &mut Screen, acts: &mut Acts) {
    let Some(mut d) = sc.dialog.take() else { return };
    let (th, lang) = (ui.th, st.lang());
    ui.g.fill(rect(0.0, 0.0, ui.w, ui.h), th.veil);
    let fh = ui.m(36.0, 40.0);
    let rowh = fh + ui.m(26.0, 28.0) + 10.0;
    let mut w: f32 = ui.m(440.0, 560.0);
    let body = match &d {
        Dialog::Import { map, .. } => rowh * if *map == st.maps.len() { 3.0 } else { 2.0 },
        Dialog::Confirm { text, .. } => { let s = shown(lang, text); ui.g.height(&s, Text::new(14.0, 0).wrap(), w - 44.0) + 6.0 }
        Dialog::Prompt { .. } => fh + 4.0,
        Dialog::DeleteMap { .. } => 30.0 + rowh,
        Dialog::MoveProject => st.maps.len().min(8) as f32 * (fh + 6.0),
        Dialog::History => { w = ui.m(640.0, 760.0); if st.current().is_none_or(|p| p.history.is_empty()) { 40.0 } else { 216.0 + 28.0 + st.current().map_or(0, |p| p.history.len()).min(6) as f32 * 30.0 } }
        Dialog::Classify { group, farms, .. } => rowh * 3.0 + if *group == st.db.groups.iter().filter(|g| !g.derived).count() { rowh + 190.0 + if farms.is_empty() { rowh } else { 0.0 } } else { 0.0 },
    };
    let title_h = 44.0;
    let h = (22.0 + title_h + body + 16.0 + fh + 18.0).min(ui.h - 24.0);
    let v = ui.spring_from(id("dialog"), 0.88, 1.0, true);
    let r = rect((ui.w - w) / 2.0, (ui.h - h) / 2.0 + (1.0 - v) * 60.0, w, h);
    ui.floating(r, if th.glass() { 26.0 } else { 12.0 });
    let i = rect(r.x + 22.0, r.y + 18.0, r.w - 44.0, r.h - 36.0);
    let title = match &d {
        Dialog::Import { .. } => t(lang, "importTitle").into(), Dialog::Confirm { .. } => t(lang, "sure").into(),
        Dialog::Prompt { title, .. } => match title.strip_prefix('\u{1}') { Some(item) => format!("{} · {item}", t(lang, "note")), None => t(lang, title).into() },
        Dialog::DeleteMap { id, .. } => format!("{}: {}", t(lang, "deleteMap"), st.maps.iter().find(|m| &m.id == id).map_or("", |m| &m.name)),
        Dialog::MoveProject => t(lang, "changeMap").into(), Dialog::History => format!("{} · {}", t(lang, "history"), st.current().map_or("", |p| &p.name)),
        Dialog::Classify { raw, .. } => format!("{}: {raw}", t(lang, "classifyTitle")),
    };
    let icon = match &d { Dialog::Confirm { safe: false, .. } => "warning", Dialog::History => "history", _ => "" };
    let note = match &d { Dialog::Import { .. } => t(lang, "noteImportMap"), Dialog::Classify { .. } => t(lang, "noteClassify"), Dialog::History => t(lang, "noteHistory"), Dialog::Prompt { may_be_empty: true, .. } => t(lang, "noteItemNote"), _ => "" };
    card_title(ui, rect(i.x, i.y, i.w, 32.0), icon, &title, note);
    let mut y = i.y + title_h;
    let label = |ui: &mut Ui, y: f32, text: &str| ui.g.text(text, rect(i.x, y, i.w, ui.m(24.0, 26.0)), Text::new(13.0, th.muted).bold());
    let lh = ui.m(26.0, 28.0);
    let foot = rect(i.x, r.bottom() - 18.0 - fh, i.w, fh);
    let (mut ok, mut no) = (false, false);
    let mut enter = false;
    let mut yes = (t(lang, "save"), Btn::Primary);
    let fresh = ui.opened("dialog");
    match &mut d {
        Dialog::Import { name, map, new_map, .. } => {
            yes.0 = t(lang, "create");
            if fresh { ui.focus("d-name"); }
            label(ui, y, t(lang, "projectName"));
            enter |= ui.input("d-name", rect(i.x, y + lh, i.w, fh), name, "").enter;
            y += rowh;
            label(ui, y, t(lang, "map"));
            let mut items: Vec<String> = st.maps.iter().map(|m| m.name.clone()).collect();
            items.push(t(lang, "newMap").into());
            if let Some(n) = ui.dropdown("d-map", rect(i.x, y + lh, i.w, fh), &items, *map) { *map = n; if n == st.maps.len() { ui.focus("d-new"); } }
            y += rowh;
            if *map == st.maps.len() { label(ui, y, t(lang, "newMapName")); enter |= ui.input("d-new", rect(i.x, y + lh, i.w, fh), new_map, "").enter; }
        }
        Dialog::Confirm { text, yes: k, safe, .. } => {
            yes = (t(lang, k), if *safe { Btn::Primary } else { Btn::Danger });
            let s = shown(lang, text);
            ui.g.text(&s, rect(i.x, y, i.w, body), Text::new(14.0, th.ink).wrap());
        }
        Dialog::Prompt { text, .. } => { if fresh { ui.focus("d-text"); } enter |= ui.input("d-text", rect(i.x, y, i.w, fh), text, "").enter; }
        Dialog::DeleteMap { id, to } => {
            yes = (t(lang, "delete"), Btn::Danger);
            ui.g.text(t(lang, "deleteMapQ"), rect(i.x, y, i.w, 24.0), Text::new(14.0, th.ink));
            y += 30.0;
            label(ui, y, t(lang, "moveTo"));
            let mut items: Vec<String> = st.maps.iter().filter(|m| m.id != *id).map(|m| m.name.clone()).collect();
            items.push(format!("— {} —", t(lang, "deleteProjectsToo")));
            if let Some(n) = ui.dropdown("d-to", rect(i.x, y + lh, i.w, fh), &items, *to) { *to = n; }
        }
        Dialog::MoveProject => {
            let view = rect(i.x - 4.0, y, i.w + 8.0, body);
            let off = ui.scroll("d-maps", view, st.maps.len() as f32 * (fh + 6.0), 0.0);
            let cur = st.current().map(|p| (p.id.clone(), p.map_id.clone()));
            ui.clip(view, |ui| for (n, m) in st.maps.iter().enumerate() {
                let on = cur.as_ref().is_some_and(|c| c.1 == m.id);
                if ui.button(("d-map", n), rect(i.x, y + n as f32 * (fh + 6.0) - off, i.w - 8.0, fh), "maps", &m.name, if on { Btn::On } else { Btn::Plain }) {
                    if let Some((p, _)) = cur.clone() { let m = m.id.clone(); acts.push(Box::new(move |s, sc| { s.move_project(&p, &m); sc.dialog = None; })); }
                }
            });
        }
        Dialog::History => { if let Some(p) = st.current() { history(ui, lang, p, rect(i.x, y, i.w, body)); } }
        Dialog::Classify { group, new_group, farms, how, vi, stack, .. } => {
            let mut gs: Vec<&Group> = st.db.groups.iter().filter(|g| !g.derived).collect();
            gs.sort_by_key(|g| fold(group_name(g, lang).0));
            let mut items: Vec<String> = gs.iter().map(|g| group_name(g, lang).0.to_string()).collect();
            items.push(t(lang, "newGroup").into());
            label(ui, y, t(lang, "group"));
            if let Some(n) = ui.dropdown("d-group", rect(i.x, y + lh, i.w, fh), &items, *group) { *group = n; }
            y += rowh;
            if *group == gs.len() {
                label(ui, y, t(lang, "newGroupName"));
                ui.input("d-gname", rect(i.x, y + lh, i.w, fh), new_group, "");
                y += rowh;
                label(ui, y, &format!("{} ({})", t(lang, "farms"), t(lang, "noteTickNone")));
                let view = rect(i.x, y + lh, i.w, 156.0);
                ui.g.stroke(view, 8.0, 1.0, th.edge);
                let off = ui.scroll("d-farms", view, st.db.farms.len() as f32 * 28.0 + 8.0, 0.0);
                ui.clip(view.inset(1.0), |ui| for (n, f) in st.db.farms.iter().enumerate() {
                    let c = rect(view.x + 8.0, view.y + 4.0 + n as f32 * 28.0 - off, view.w - 24.0, 28.0);
                    if !ui.seen(c) { continue; }
                    let on = farms.contains(&f.id);
                    let k = id(("d-farm", n));
                    let a = ui.press(k, c);
                    ui.check_mark(k, rect(c.x, c.cy() - 9.0, 18.0, 18.0), on, a.hover, 1.0);
                    ui.g.text(farm_name(f, lang), rect(c.x + 27.0, c.y, c.w - 30.0, c.h), Text::new(13.0, th.ink));
                    if a.clicked { if on { farms.retain(|x| *x != f.id); } else { farms.push(f.id.clone()); } }
                });
                y += 190.0;
                if farms.is_empty() { label(ui, y, t(lang, "howTo")); ui.input("d-how", rect(i.x, y + lh, i.w, fh), how, ""); y += rowh; }
            }
            label(ui, y, t(lang, "viName"));
            ui.input("d-vi", rect(i.x, y + lh, i.w, fh), vi, "");
            y += rowh;
            label(ui, y, t(lang, "stackSize"));
            if let Some(n) = ui.seg("d-stack", i.x, y + lh, fh, &["64".into(), "16".into(), "1".into()], *stack) { *stack = n; }
        }
    }
    // buttons: the focus starts on Cancel, so a stray Enter never confirms
    let only_close = matches!(d, Dialog::History | Dialog::MoveProject);
    let mut x = foot.right();
    if !only_close { let bw = ui.btn_width("", yes.0).max(72.0); x -= bw; ok = ui.button("d-ok", rect(x, foot.y, bw, fh), "", yes.0, yes.1); x -= 8.0; }
    let cancel = t(lang, if matches!(d, Dialog::History) { "close" } else { "cancel" });
    let bw = ui.btn_width("", cancel).max(72.0);
    if fresh && !matches!(d, Dialog::Import { .. } | Dialog::Prompt { .. }) { ui.focus("d-no"); ui.s.ring = true; } // Enter works even when the dialog was opened with the mouse
    no |= ui.button("d-no", rect(x - bw, foot.y, bw, fh), "", cancel, Btn::Plain);
    no |= ui.key(vk::ESC) || (ui.i.pressed && ui.enabled && !r.has(ui.i.mouse));
    if no { ui.i.pressed = false; ui.unfocus(); ui.busy = true; return; } // the dialog stays taken: closed
    if (ok || enter) && ready(&d, st) {
        ui.unfocus();
        acts.push(Box::new(move |st, sc| finish(d, st, sc)));
        return;
    }
    sc.dialog = Some(d);
}
/// Sentences are given as keys where possible.
fn shown(lang: Lang, text: &str) -> String { if text.contains(' ') { text.into() } else { t(lang, text).into() } }
fn ready(d: &Dialog, st: &Store) -> bool {
    match d {
        Dialog::Import { map, new_map, .. } => *map < st.maps.len() || !new_map.trim().is_empty(),
        Dialog::Prompt { text, may_be_empty, .. } => *may_be_empty || !text.trim().is_empty(),
        Dialog::Classify { group, new_group, .. } => *group < st.db.groups.iter().filter(|g| !g.derived).count() || !new_group.trim().is_empty(),
        _ => true,
    }
}
fn finish(d: Dialog, st: &mut Store, sc: &mut Screen) {
    match d {
        Dialog::Import { schematic, rows, name, map, new_map, archived } => {
            let m = match st.maps.get(map) { Some(m) => m.id.clone(), None => st.add_map(&new_map) };
            st.import(&schematic, &rows, &name, &m, archived);
        }
        Dialog::Confirm { act, .. } => run(act, String::new(), st, sc),
        Dialog::Prompt { text, act, .. } => run(act, text.trim().into(), st, sc),
        Dialog::DeleteMap { id, to } => { let m = st.maps.iter().filter(|m| m.id != id).nth(to).map(|m| m.id.clone()); st.delete_map(&id, m.as_deref()); }
        Dialog::Classify { raw, group, new_group, farms, how, vi, stack } => {
            let lang = st.lang();
            let mut gs: Vec<&Group> = st.db.groups.iter().filter(|g| !g.derived).collect();
            gs.sort_by_key(|g| fold(group_name(g, lang).0));
            let gid = gs.get(group).map(|g| g.id.clone());
            let new = gid.is_none().then(|| (new_group.trim().to_string(), farms, how));
            st.classify(&raw, &gid.unwrap_or_default(), new, &vi, [64, 16, 1][stack]);
        }
        Dialog::MoveProject | Dialog::History => {}
    }
}

fn history(ui: &mut Ui, lang: Lang, p: &Project, r: Rect) {
    let th = ui.th;
    if p.history.is_empty() { return ui.g.text(t(lang, "historyEmpty"), r, Text::new(14.0, th.muted)); }
    let c = rect(r.x + 44.0, r.y + 10.0, r.w - 60.0, 180.0);
    let s = Text::new(12.0, th.muted);
    for n in 0..5 { let v = n as f32 / 4.0; let y = c.bottom() - v * c.h; ui.g.fill(rect(c.x, y, c.w, 1.0), th.line); ui.g.text(&format!("{}%", n * 25), rect(r.x, y - 9.0, 38.0, 18.0), s.right()); }
    let grow = ui.spring_from(id("history"), 0.0, 1.0, false);
    let at = |n: usize| { let h = &p.history[n]; let v = if h.total_types == 0 { 0.0 } else { h.done_types as f32 / h.total_types as f32 }; (if p.history.len() > 1 { c.x + c.w * n as f32 / (p.history.len() - 1) as f32 } else { c.cx() }, c.bottom() - v * c.h * grow) };
    for n in 1..p.history.len() { ui.g.line(at(n - 1), at(n), 2.5, th.done); }
    for n in 0..p.history.len() { let (x, y) = at(n); ui.g.circle(x, y, 4.0, th.done); ui.tip(rect(x - 8.0, y - 8.0, 16.0, 16.0), &p.history[n].date); }
    let cols = [(0.0, "date"), (0.27, "doneTypesCol"), (0.52, ""), (0.68, "missingCol")];
    let mut y = r.y + 216.0;
    for (x, k) in cols { ui.g.text(if k.is_empty() { "%" } else { t(lang, k) }, rect(r.x + r.w * x, y, r.w * 0.3, 24.0), Text::new(12.5, th.muted).bold()); }
    y += 26.0;
    let view = rect(r.x, y, r.w, r.bottom() - y);
    let off = ui.scroll("history", view, p.history.len() as f32 * 30.0, 0.0);
    ui.clip(view, |ui| for (n, h) in p.history.iter().rev().enumerate() {
        let c = rect(r.x, y + n as f32 * 30.0 - off, r.w, 30.0);
        if !ui.seen(c) { continue; }
        ui.g.fill(rect(c.x, c.y, c.w, 1.0), th.line);
        let v = if h.total_types == 0 { 0 } else { h.done_types * 100 / h.total_types };
        for ((x, _), text) in cols.iter().zip([h.date.clone(), format!("{} / {}", h.done_types, h.total_types), format!("{v}%"), num(h.missing_qty)]) { ui.g.text(&text, rect(c.x + c.w * x, c.y, c.w * 0.3, c.h), Text::new(13.0, th.ink)); }
    });
}
