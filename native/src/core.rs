//! Everything that is not drawing: parsing, names, recipes, item states, the grouped view and the farm plan.
use crate::model::*;
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

// ---------- names ----------
pub fn norm(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase() }

/// Lower case without Vietnamese diacritics, for searching and ids.
pub fn fold(s: &str) -> String {
    s.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'đ' | 'Đ' => 'd', c => c }).collect::<String>().to_lowercase()
}
pub fn slug(s: &str) -> String {
    let f: String = fold(s).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    f.split_whitespace().collect::<Vec<_>>().join("_")
}
/// (main name, second line)
pub fn item_name<'a>(db: &'a Db, key: &str, raw: &'a str, lang: Lang) -> (&'a str, Option<&'a str>) {
    let it = db.items.get(key);
    let en = it.map_or(raw, |i| i.en.as_str());
    let vi = it.and_then(|i| i.vi.as_deref()).unwrap_or(en);
    pair(en, vi, lang)
}
pub fn group_name(g: &Group, lang: Lang) -> (&str, Option<&str>) { pair(&g.en, &g.vi, lang) }
pub fn farm_name(f: &Farm, lang: Lang) -> &str { if lang == Lang::Vi { &f.vi } else { &f.en } }
fn pair<'a>(en: &'a str, vi: &'a str, lang: Lang) -> (&'a str, Option<&'a str>) {
    match lang { Lang::En => (en, None), Lang::Vi => (vi, None), Lang::Duo => (en, (vi != en).then_some(vi)) }
}

// ---------- numbers ----------
/// 9201 → "9 201"
pub fn num(n: u64) -> String {
    let d = n.to_string();
    let mut s = String::with_capacity(d.len() + 4);
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 { s.push(' '); }
        s.push(c);
    }
    s
}
/// Rounded down, so 100% only shows when everything is there.
pub fn pct(v: f64) -> String {
    let t = (v * 1000.0 + 1e-9).floor() as i64;
    if t % 10 == 0 { format!("{}%", t / 10) } else { format!("{}.{}%", t / 10, t % 10) }
}
/// "5 shulker + 561", "19 stack + 46", or "" below one stack.
pub fn format_qty(n: u64, stack: u64) -> String {
    let (size, unit) = if n >= 27 * stack { (27 * stack, "shulker") } else if stack > 1 && n >= stack { (stack, "stack") } else { return String::new() };
    match n % size { 0 => format!("{} {unit}", n / size), r => format!("{} {unit} + {}", n / size, num(r)) }
}
/// " ≈ 3.8 shulker", or "" when it is next to nothing.
pub fn approx_shulkers(n: u64, stack: u64) -> String {
    let t = (n as f64 / (27 * stack) as f64 * 10.0).round() as u64;
    match (t, t % 10) { (0, _) => String::new(), (_, 0) => format!(" ≈ {} shulker", t / 10), _ => format!(" ≈ {}.{} shulker", t / 10, t % 10) }
}

// ---------- Litematica material list ----------
/// (schematic name, [(item name, total)])
pub fn parse_litematica(text: &str, file_name: &str) -> Option<(String, Vec<(String, u64)>)> {
    let text = text.trim_start_matches('\u{feff}');
    let mut rows: Vec<(String, u64)> = vec![];
    for line in text.lines().filter(|l| l.trim_start().starts_with('|')) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() < 4 || cells[1].is_empty() { continue; }
        let digits: String = cells[2].chars().filter(|c| !c.is_whitespace() && !matches!(c, '.' | ',')).collect();
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) { continue; }
        let Ok(total) = digits.parse::<u64>() else { continue };
        if total == 0 { continue; }
        match rows.iter_mut().find(|r| r.0 == cells[1]) { Some(r) => r.1 += total, None => rows.push((cells[1].into(), total)) }
    }
    if rows.is_empty() { return None; }
    let named = text.to_lowercase().find("schematic").and_then(|i| text.get(i..)).and_then(|rest| {
        let a = rest.find('\'')?;
        let b = rest[a + 1..].lines().next()?.rfind("' (")?;
        Some(rest[a + 1..a + 1 + b].to_string())
    });
    let stem = file_name.rsplit_once('.').map_or(file_name, |x| x.0);
    Some((named.filter(|s| !s.is_empty()).unwrap_or_else(|| stem.into()), rows))
}

// ---------- recipes ----------
pub fn craftable(db: &Db, id: &str) -> bool { db.recipes.contains_key(id) && !db.base.contains(id) }

/// Keeps first-seen order, like the lists on screen.
#[derive(Default, Clone, Debug)]
pub struct Bag(pub Vec<(String, u64)>);
impl Bag {
    pub fn add(&mut self, id: &str, n: u64) {
        match self.0.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 += n, None => self.0.push((id.into(), n)) }
    }
    pub fn get(&self, id: &str) -> u64 { self.0.iter().find(|x| x.0 == id).map_or(0, |x| x.1) }
    pub fn sum(&self) -> u64 { self.0.iter().map(|x| x.1).sum() }
    pub fn sorted(mut self) -> Self { self.0.sort_by(|a, b| b.1.cmp(&a.1)); self }
}
/// Walk down to base materials, rounding crafts up at every step. `mids` collects the steps in between.
fn walk<'a>(db: &'a Db, id: &'a str, qty: u64, path: &mut Vec<&'a str>, leaf: &mut Bag, mids: &mut Bag) {
    let recipe = db.recipes.get(id).filter(|_| qty > 0 && !db.base.contains(id) && path.len() <= 12 && !path.contains(&id));
    let Some(r) = recipe else { return leaf.add(id, qty) };
    if !path.is_empty() { mids.add(id, qty); }
    path.push(id);
    let crafts = qty.div_ceil(r.n);
    for (k, n) in &r.input { walk(db, k, crafts * n, path, leaf, mids); }
    path.pop();
}
/// (base materials, intermediate steps); both empty when the item is itself raw.
pub fn raw_materials(db: &Db, id: &str, qty: u64) -> (Bag, Bag) {
    let (mut leaf, mut mids) = (Bag::default(), Bag::default());
    if craftable(db, id) && qty > 0 { walk(db, id, qty, &mut vec![], &mut leaf, &mut mids); }
    (leaf, mids)
}
/// (needed, still missing) for a set of items.
pub fn group_raw<'a>(db: &Db, items: impl Iterator<Item = &'a Item>) -> (Bag, Bag) {
    let (mut need, mut miss) = (Bag::default(), Bag::default());
    for it in items.filter(|i| db.items.contains_key(&i.key)) {
        for (k, n) in raw_materials(db, &it.key, it.total).0 .0 { need.add(&k, n); }
        for (k, n) in raw_materials(db, &it.key, it.missing()).0 .0 { miss.add(&k, n); }
    }
    (need, miss)
}

// ---------- item state ----------
impl Item {
    pub fn missing(&self) -> u64 { self.total.saturating_sub(self.collected) }
    pub fn ratio(&self) -> f64 { if self.total == 0 { 0.0 } else { (self.collected as f64 / self.total as f64).min(1.0) } }
    /// Any progress means "collecting", reaching the total means "done".
    pub fn set_collected(&mut self, n: u64) {
        self.status = if n >= self.total { Status::Done } else if n > 0 || self.status == Status::Done { Status::Collecting } else { self.status };
        self.collected = n;
    }
}
/// Blocks gathered so far and in total; a done item counts in full.
pub fn project_qty(p: &Project) -> (u64, u64) {
    p.items.iter().fold((0, 0), |(h, t), i| (h + if i.status == Status::Done { i.total } else { i.collected.min(i.total) }, t + i.total))
}
pub fn ratio((have, total): (u64, u64)) -> f64 { if total == 0 { 0.0 } else { have as f64 / total as f64 } }
pub fn count(p: &Project, s: Status) -> usize { p.items.iter().filter(|i| i.status == s).count() }

/// Replace or append today's snapshot, only when something changed.
pub fn add_history(p: &mut Project, date: &str) {
    let pt = HistoryPoint { date: date.into(), done_types: count(p, Status::Done), total_types: p.items.len(), missing_qty: p.items.iter().map(Item::missing).sum() };
    match p.history.last_mut() {
        Some(l) if l.done_types == pt.done_types && l.missing_qty == pt.missing_qty && l.total_types == pt.total_types => {}
        Some(l) if l.date == date => *l = pt,
        _ => p.history.push(pt),
    }
}

// ---------- grouped view ----------
pub struct ViewGroup {
    pub key: String, // group id, plus "#nf" for the non-farmable half of a derived group
    pub group: String,
    pub farmable: bool,
    pub farms: Vec<String>,
    pub owned_farms: usize,
    pub items: Vec<usize>, // indexes into project.items
    /// over the whole build, finished items included: the list is sorted by these, so groups keep their place
    pub types: usize,
    pub done: usize,
    pub qty: u64,
}
#[derive(Default)]
pub struct View {
    pub farm_owned: Vec<ViewGroup>,
    pub farm_missing: Vec<ViewGroup>,
    pub not_farmable: Vec<ViewGroup>,
    pub unclassified: Vec<usize>,
    pub done: Vec<ViewGroup>,
    pub done_count: usize,
    pub missing_types: usize,
    pub missing_qty: u64,
}
impl View {
    pub fn is_empty(&self) -> bool { self.missing_types == 0 && self.done_count == 0 }
    pub fn missing(&self) -> impl Iterator<Item = &ViewGroup> { self.farm_owned.iter().chain(&self.farm_missing).chain(&self.not_farmable) }
}

fn build_groups(db: &Db, p: &Project, idx: &[usize], map: Option<&GameMap>) -> Vec<ViewGroup> {
    let mut out: Vec<ViewGroup> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    for &i in idx {
        let it = &p.items[i];
        let Some(d) = db.items.get(&it.key) else { continue };
        let g = db.group(&d.group);
        let derived = g.is_some_and(|g| g.derived);
        let farms: &[String] = if derived { &d.farms } else { g.map_or(&[], |g| &g.farms) };
        let farmable = if derived { d.farmable } else { !farms.is_empty() };
        let gid = g.map_or("?", |g| &g.id);
        let key = if derived && !farmable { format!("{gid}#nf") } else { gid.to_string() };
        let n = *at.entry(key.clone()).or_insert_with(|| {
            out.push(ViewGroup { key, group: gid.into(), farmable, farms: vec![], owned_farms: 0, items: vec![], types: 0, done: 0, qty: 0 });
            out.len() - 1
        });
        let vg = &mut out[n];
        for f in farms { if !vg.farms.contains(f) { vg.farms.push(f.clone()); } }
        vg.items.push(i);
        vg.types += 1;
        vg.done += (it.status == Status::Done) as usize;
        vg.qty += it.total;
    }
    for g in &mut out { g.owned_farms = g.farms.iter().filter(|f| map.is_some_and(|m| m.owns(f))).count(); }
    out
}

pub fn build_view(db: &Db, p: &Project, map: Option<&GameMap>, set: &Settings, search: &str) -> View {
    let q = fold(search);
    let shown = |it: &Item| {
        let f = &set.status_filter;
        let st = match it.status { Status::None => "none", Status::Collecting => "collecting", Status::Done => "done" };
        if f != "all" && f != st { return false; }
        if q.is_empty() { return true; }
        let d = db.items.get(&it.key);
        [Some(it.name.as_str()), d.map(|d| d.en.as_str()), d.and_then(|d| d.vi.as_deref())].into_iter().flatten().any(|s| fold(s).contains(&q))
    };
    let all: Vec<usize> = (0..p.items.len()).collect();
    let (done, open): (Vec<usize>, Vec<usize>) = all.iter().copied().filter(|&i| shown(&p.items[i])).partition(|&i| p.items[i].status == Status::Done);
    let whole: HashMap<String, (usize, usize, u64)> = build_groups(db, p, &all, map).into_iter().map(|g| (g.key, (g.types, g.done, g.qty))).collect();
    let sorted = |idx: &[usize]| {
        let mut gs = build_groups(db, p, idx, map);
        let gname = |g: &ViewGroup| fold(db.group(&g.group).map_or("?", |x| group_name(x, set.lang).0));
        for g in &mut gs {
            (g.types, g.done, g.qty) = whole[&g.key];
            g.items.sort_by(|&a, &b| {
                let (a, b) = (&p.items[a], &p.items[b]);
                let o = if set.sort == Sort::Name { fold(item_name(db, &a.key, &a.name, set.lang).0).cmp(&fold(item_name(db, &b.key, &b.name, set.lang).0)) } else { b.total.cmp(&a.total) };
                if set.reverse { o.reverse() } else { o }
            });
        }
        gs.sort_by(|a, b| {
            let o = match set.sort { Sort::Farm => b.types.cmp(&a.types).then(b.qty.cmp(&a.qty)), Sort::Qty => b.qty.cmp(&a.qty), Sort::Name => std::cmp::Ordering::Equal }.then_with(|| gname(a).cmp(&gname(b)));
            if set.reverse { o.reverse() } else { o }
        });
        gs
    };
    let mut v = View {
        done: sorted(&done), done_count: done.len(), missing_types: open.len(), missing_qty: open.iter().map(|&i| p.items[i].missing()).sum(),
        unclassified: open.iter().copied().filter(|&i| !db.items.contains_key(&p.items[i].key)).collect(), ..View::default()
    };
    for g in sorted(&open) {
        if !g.farmable { v.not_farmable.push(g) } else if g.owned_farms > 0 { v.farm_owned.push(g) } else { v.farm_missing.push(g) }
    }
    v
}

// ---------- farm plan ----------
pub struct PlanItem { pub project: String, pub project_name: String, pub key: String, pub name: String, pub missing: u64 }
pub struct Plan { pub farm: String, pub owned: bool, pub units: u64, pub raw: Bag, pub items: Vec<PlanItem>, pub projects: HashSet<String> }

/// What every unfinished item of every build on `map` still needs, per farm, biggest first.
pub fn farm_plan<'a>(db: &Db, projects: impl Iterator<Item = &'a Project>, map: &GameMap) -> Vec<Plan> {
    let mut plans: Vec<Plan> = vec![];
    for pr in projects.filter(|p| p.map_id == map.id) {
        for it in pr.items.iter().filter(|i| i.status != Status::Done && i.missing() > 0 && db.items.contains_key(&i.key)) {
            let mut raw = raw_materials(db, &it.key, it.missing()).0;
            if raw.0.is_empty() { raw.add(&it.key, it.missing()); }
            let mut touched: Vec<&str> = vec![];
            for (leaf, qty) in &raw.0 {
                let Some(d) = db.items.get(leaf) else { continue };
                let Some(g) = db.group(&d.group) else { continue };
                let farms: &[String] = if !g.derived { &g.farms } else if d.farmable { &d.farms } else { &[] };
                for f in farms {
                    let n = plans.iter().position(|p| &p.farm == f).unwrap_or_else(|| {
                        plans.push(Plan { farm: f.clone(), owned: map.owns(f), units: 0, raw: Bag::default(), items: vec![], projects: HashSet::new() });
                        plans.len() - 1
                    });
                    let p = &mut plans[n];
                    p.units += qty;
                    p.raw.add(leaf, *qty);
                    p.projects.insert(pr.id.clone());
                    if !touched.contains(&f.as_str()) {
                        touched.push(f);
                        p.items.push(PlanItem { project: pr.id.clone(), project_name: pr.name.clone(), key: it.key.clone(), name: it.name.clone(), missing: it.missing() });
                    }
                }
            }
        }
    }
    for p in &mut plans { p.raw.0.sort_by(|a, b| b.1.cmp(&a.1)); p.items.sort_by(|a, b| b.missing.cmp(&a.missing)); }
    plans.sort_by(|a, b| b.units.cmp(&a.units));
    plans
}
