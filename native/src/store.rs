//! Application state, saving, and every action the screens can take.
use crate::{core::*, i18n::t, model::*, platform};
use std::{collections::HashSet, fs, path::{Path, PathBuf}, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab { List, Plan, Maps, Settings }

pub enum UndoWhat { Items { project: String, before: Vec<Item> }, Farm { map: String, farm: String } }
pub struct Undo { pub text: String, pub at: Instant, pub what: UndoWhat }
pub const UNDO_SECS: u64 = 8;

pub struct Store {
    pub dir: PathBuf,
    pub db: Db,
    pub maps: Vec<GameMap>,
    pub projects: Vec<Project>,
    pub set: Settings,
    pub tab: Tab,
    pub search: String,
    pub closed: HashSet<String>,   // collapsed group cards
    pub raw_open: HashSet<String>, // groups showing their raw total
    pub open: HashSet<String>,     // rows with an open panel
    pub selected: Vec<String>,
    pub undo: Option<Undo>,
    pub just_done: Option<(String, Instant)>,
    pub selected_map: Option<String>,
    pub error: Option<(String, Instant)>,
    /// goes up on every data or setting change: cached views compare it
    pub rev: u64,
    dirty: Vec<Dirty>,
    dirty_at: Option<Instant>,
}
#[derive(PartialEq, Clone)]
enum Dirty { Settings, Maps, Overrides, Project(String) }

pub fn load_db(dir: &Path) -> Result<Db, String> {
    fn read<T: serde::de::DeserializeOwned>(dir: &Path, f: &str) -> Result<T, String> {
        let p = dir.join("database").join(f);
        let b = fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        serde_json::from_slice(&b).map_err(|e| format!("{f}: {e}"))
    }
    let items: Vec<DbItem> = read(dir, "items.json")?;
    let mut db = Db {
        items: items.into_iter().map(|i| (i.id.clone(), i)).collect(),
        groups: read(dir, "groups.json")?, farms: read(dir, "farms.json")?, recipes: read(dir, "recipes.json")?,
        names: read(dir, "lang_index.json")?, base: HashSet::new(), overrides: Overrides::default(),
        info: read::<serde_json::Value>(dir, "meta.json").ok().and_then(|m| m["game"].as_str().and_then(|s| s.lines().next().map(str::to_string))).unwrap_or_default(),
    };
    let ov = read(dir, "user_overrides.json").unwrap_or_default();
    apply_overrides(&mut db, ov);
    Ok(db)
}
fn apply_overrides(db: &mut Db, ov: Overrides) {
    for id in db.overrides.items.keys() { db.items.remove(id); }
    db.names.retain(|_, id| !id.starts_with("custom:"));
    for g in &ov.groups { match db.groups.iter_mut().find(|x| x.id == g.id) { Some(x) => *x = g.clone(), None => db.groups.push(g.clone()) } }
    for (id, o) in &ov.items {
        db.items.insert(id.clone(), DbItem { id: id.clone(), en: o.name.clone(), vi: o.vi.clone(), stack: o.stack.unwrap_or(64), group: o.group.clone(), farmable: false, farms: vec![] });
        db.names.insert(norm(&o.name), id.clone());
    }
    db.base = db.groups.iter().flat_map(|g| g.base.iter().cloned()).collect();
    db.overrides = ov;
}
fn resolve(db: &Db, p: &mut Project) -> bool {
    let mut changed = false;
    for it in p.items.iter_mut().filter(|i| !db.items.contains_key(&i.key)) {
        if let Some(id) = db.names.get(&norm(&it.name)) { it.key = id.clone(); changed = true; }
    }
    changed
}
pub fn new_id(prefix: &str) -> String {
    let mut n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()) / 100;
    let mut s = vec![];
    while n > 0 { s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]); n /= 36; }
    s.reverse();
    format!("{prefix}_{}", String::from_utf8(s).unwrap())
}

/// Write through a temp file; `backup` first keeps a copy (the 10 newest per file).
pub fn write_file(dir: &Path, rel: &str, text: &str, backup: bool) -> std::io::Result<()> {
    let p = dir.join(rel);
    if let Some(d) = p.parent() { fs::create_dir_all(d)?; }
    if backup && p.exists() {
        let b = dir.join("data").join("backups");
        fs::create_dir_all(&b)?;
        let base = format!("{}.", rel.replace(['/', '\\'], "__"));
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let _ = fs::copy(&p, b.join(format!("{base}{ms}.bak")));
        let mut mine: Vec<PathBuf> = fs::read_dir(&b)?.flatten().map(|e| e.path()).filter(|q| q.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&base))).collect();
        mine.sort();
        for old in mine.iter().rev().skip(10) { let _ = fs::remove_file(old); }
    }
    let tmp = p.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, &p)
}

impl Store {
    pub fn load(dir: PathBuf) -> Result<Store, String> {
        let db = load_db(&dir)?;
        let data = dir.join("data");
        let _ = fs::create_dir_all(data.join("projects"));
        let raw: serde_json::Value = fs::read(data.join("app.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(serde_json::json!({}));
        let mut set = read_settings(&raw);
        if raw.get("anim").is_none() && (raw["animations"] == false || !platform::system_animations()) { set.anim = "off".into(); }
        let mut maps: Vec<GameMap> = fs::read(data.join("maps.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let fresh = maps.is_empty();
        if fresh { maps.push(GameMap { id: new_id("m"), name: t(set.lang, "defaultMap").into(), ..Default::default() }); }
        let mut projects: Vec<Project> = fs::read_dir(data.join("projects")).into_iter().flatten().flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json")).filter_map(|p| serde_json::from_slice(&fs::read(p).ok()?).ok()).collect();
        for p in &mut projects {
            resolve(&db, p);
            if !maps.iter().any(|m| m.id == p.map_id) { p.map_id = maps[0].id.clone(); }
        }
        projects.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        if !set.current_project.as_ref().is_some_and(|c| projects.iter().any(|p| &p.id == c)) { set.current_project = projects.first().map(|p| p.id.clone()); }
        let mut s = Store {
            dir, db, selected_map: maps.first().map(|m| m.id.clone()), maps, projects, set, tab: Tab::List, search: String::new(), closed: HashSet::new(), raw_open: HashSet::new(),
            open: HashSet::new(), selected: vec![], undo: None, just_done: None, error: None, rev: 1, dirty: vec![], dirty_at: None,
        };
        if fresh { s.touch(Dirty::Maps); }
        Ok(s)
    }
    pub fn anim(&self) -> bool { self.set.anim != "off" }
    pub fn lang(&self) -> Lang { self.set.lang }

    // ---------- saving ----------
    fn touch(&mut self, d: Dirty) {
        self.rev += 1;
        if !self.dirty.contains(&d) { self.dirty.push(d); }
        self.dirty_at = Some(Instant::now());
    }
    /// Time until pending changes should be written, if there are any.
    pub fn save_in(&self) -> Option<Duration> { self.dirty_at.map(|t| Duration::from_millis(500).saturating_sub(t.elapsed())) }
    pub fn unsaved(&self) -> bool { !self.dirty.is_empty() }
    pub fn flush(&mut self) {
        self.dirty_at = None;
        for d in std::mem::take(&mut self.dirty) {
            let r = match &d {
                Dirty::Settings => write_file(&self.dir, "data/app.json", &json(&self.set), false),
                Dirty::Maps => write_file(&self.dir, "data/maps.json", &json(&self.maps), true),
                Dirty::Overrides => write_file(&self.dir, "database/user_overrides.json", &json(&self.db.overrides), true),
                Dirty::Project(id) => {
                    let rel = format!("data/projects/{id}.json");
                    match self.projects.iter().find(|p| &p.id == id) {
                        Some(p) => write_file(&self.dir, &rel, &serde_json::to_string(p).unwrap(), true),
                        None => { let f = self.dir.join(&rel); if f.exists() { fs::remove_file(f) } else { Ok(()) } }
                    }
                }
            };
            if let Err(e) = r {
                self.error = Some((format!("{}: {e}", t(self.lang(), "saveError")), Instant::now()));
                self.dirty.push(d); // tried again with the next change, and when closing
            }
        }
    }

    // ---------- settings and navigation ----------
    pub fn edit_settings(&mut self, f: impl FnOnce(&mut Settings)) { f(&mut self.set); self.touch(Dirty::Settings); }
    pub fn set_tab(&mut self, tab: Tab) { if self.tab != tab { self.tab = tab; self.search.clear(); self.selected.clear(); self.rev += 1; } }
    fn fresh_view(&mut self) { self.search.clear(); self.open.clear(); self.closed.clear(); self.selected.clear(); }
    pub fn current(&self) -> Option<&Project> { self.set.current_project.as_ref().and_then(|c| self.projects.iter().find(|p| &p.id == c)) }
    pub fn map_of(&self, p: &Project) -> Option<&GameMap> { self.maps.iter().find(|m| m.id == p.map_id) }
    pub fn select_project(&mut self, id: &str) {
        if self.set.current_project.as_deref() != Some(id) { self.fresh_view(); self.edit_settings(|s| s.current_project = Some(id.into())); }
        self.set_tab(Tab::List);
    }

    // ---------- builds ----------
    fn edit_project(&mut self, id: &str, f: impl FnOnce(&mut Project)) {
        let Some(p) = self.projects.iter_mut().find(|p| p.id == id) else { return };
        f(p);
        add_history(p, &platform::today());
        p.updated_at = platform::now_iso();
        self.touch(Dirty::Project(id.into()));
    }
    fn add_project(&mut self, p: Project) {
        let id = p.id.clone();
        self.projects.insert(0, p);
        self.fresh_view();
        self.touch(Dirty::Project(id.clone()));
        self.edit_settings(|s| s.current_project = Some(id));
        self.tab = Tab::List;
    }
    pub fn import(&mut self, schematic: &str, rows: &[(String, u64)], name: &str, map_id: &str, archived: Option<String>) {
        let now = platform::now_iso();
        let items = rows.iter().map(|(n, total)| Item { key: self.db.names.get(&norm(n)).cloned().unwrap_or_else(|| format!("?{n}")), name: n.clone(), total: *total, status: Status::None, collected: 0 }).collect();
        let name = if name.trim().is_empty() { schematic } else { name.trim() };
        self.add_project(Project { id: new_id("p"), name: name.into(), schematic: schematic.into(), map_id: map_id.into(), created_at: now.clone(), updated_at: now, import_file: archived, items, history: vec![] });
    }
    pub fn rename_project(&mut self, id: &str, name: &str) { self.edit_project(id, |p| p.name = name.into()); }
    pub fn move_project(&mut self, id: &str, map: &str) { self.edit_project(id, |p| p.map_id = map.into()); }
    pub fn reset_project(&mut self, id: &str) { self.edit_project(id, |p| for i in &mut p.items { i.status = Status::None; i.collected = 0; }); }
    pub fn duplicate(&mut self, id: &str) {
        let Some(mut p) = self.projects.iter().find(|p| p.id == id).cloned() else { return };
        p.id = new_id("p");
        p.name += " (2)";
        p.created_at = platform::now_iso();
        p.updated_at = p.created_at.clone();
        self.add_project(p);
    }
    pub fn delete_project(&mut self, id: &str) {
        let map = self.projects.iter().find(|p| p.id == id).map(|p| p.map_id.clone());
        self.projects.retain(|p| p.id != id);
        self.touch(Dirty::Project(id.into()));
        self.repair_current(map.as_deref());
    }
    /// After deletions: open another build, one on the same map if possible.
    fn repair_current(&mut self, map: Option<&str>) {
        if self.current().is_some() { return; }
        self.fresh_view();
        let next = self.projects.iter().find(|p| Some(p.map_id.as_str()) == map).or(self.projects.first()).map(|p| p.id.clone());
        self.edit_settings(|s| s.current_project = next);
    }

    // ---------- items ----------
    fn edit_items(&mut self, keys: &[String], ask_undo: bool, f: impl Fn(&mut Item)) {
        let (Some(id), lang) = (self.set.current_project.clone(), self.lang()) else { return };
        let Some(p) = self.projects.iter().find(|p| p.id == id) else { return };
        let (mut before, mut last) = (vec![], None);
        for it in p.items.iter().filter(|i| keys.contains(&i.key)) {
            let mut n = it.clone();
            f(&mut n);
            if n == *it { continue; }
            if n.status == Status::Done && it.status != Status::Done { self.just_done = Some((n.key.clone(), Instant::now())); self.open.remove(&n.key); }
            if ask_undo || (n.status == Status::Done && it.status != Status::Done) { last = Some(n); }
            before.push(it.clone());
        }
        if before.is_empty() { return; }
        if let Some(n) = last {
            let what = if before.len() > 1 { format!("{} item", before.len()) } else { item_name(&self.db, &n.key, &n.name, lang).0.to_string() };
            self.undo = Some(Undo { text: format!("{what} → {}", t(lang, status_key(n.status))), at: Instant::now(), what: UndoWhat::Items { project: id.clone(), before } });
        }
        self.edit_project(&id, |p| p.items.iter_mut().filter(|i| keys.contains(&i.key)).for_each(f));
    }
    pub fn set_status(&mut self, keys: &[String], s: Status) { self.edit_items(keys, true, |i| i.status = s); }
    pub fn set_collected(&mut self, key: &str, n: u64) { self.edit_items(&[key.into()], false, |i| i.set_collected(n)); }
    pub fn toggle_done(&mut self, key: &str) {
        let Some(it) = self.current().and_then(|p| p.items.iter().find(|i| i.key == key)) else { return };
        let s = if it.status != Status::Done { Status::Done } else if it.collected > 0 { Status::Collecting } else { Status::None };
        self.set_status(&[key.into()], s);
    }
    pub fn run_undo(&mut self) {
        match self.undo.take().map(|u| u.what) {
            Some(UndoWhat::Items { project, before }) => self.edit_project(&project, |p| for b in before { if let Some(i) = p.items.iter_mut().find(|i| i.key == b.key) { *i = b; } }),
            Some(UndoWhat::Farm { map, farm }) => { self.toggle_farm(&map, &farm); self.undo = None; }
            None => {}
        }
    }

    // ---------- maps and farms ----------
    fn edit_map(&mut self, id: &str, f: impl FnOnce(&mut GameMap)) { if let Some(m) = self.maps.iter_mut().find(|m| m.id == id) { f(m); self.touch(Dirty::Maps); } }
    pub fn add_map(&mut self, name: &str) -> String {
        let m = GameMap { id: new_id("m"), name: if name.trim().is_empty() { "Map".into() } else { name.trim().into() }, ..Default::default() };
        let id = m.id.clone();
        self.maps.push(m);
        self.selected_map = Some(id.clone());
        self.touch(Dirty::Maps);
        id
    }
    pub fn rename_map(&mut self, id: &str, name: &str) { self.edit_map(id, |m| m.name = name.into()); }
    /// Its builds go to `to`, or are deleted with it.
    pub fn delete_map(&mut self, id: &str, to: Option<&str>) {
        if self.maps.len() < 2 { return; }
        for p in self.projects.iter().filter(|p| p.map_id == id).map(|p| p.id.clone()).collect::<Vec<_>>() {
            match to { Some(m) => self.move_project(&p, m), None => { self.projects.retain(|x| x.id != p); self.touch(Dirty::Project(p)); } }
        }
        self.maps.retain(|m| m.id != id);
        self.selected_map = self.maps.first().map(|m| m.id.clone());
        self.touch(Dirty::Maps);
        self.repair_current(None);
    }
    pub fn toggle_farm(&mut self, map: &str, farm: &str) {
        let lang = self.lang();
        let had = self.maps.iter().any(|m| m.id == map && m.owns(farm));
        self.edit_map(map, |m| if had { m.owned_farms.retain(|f| f != farm) } else { m.owned_farms.push(farm.into()) });
        let name = self.db.farm(farm).map_or(farm, |f| farm_name(f, lang));
        self.undo = Some(Undo { text: format!("{name} → {}", t(lang, if had { "notOwnedFarm" } else { "ownedFarm" })), at: Instant::now(), what: UndoWhat::Farm { map: map.into(), farm: farm.into() } });
    }
    pub fn set_note(&mut self, map: &str, farm: bool, key: &str, text: &str) {
        self.edit_map(map, |m| {
            let notes = if farm { &mut m.farm_notes } else { &mut m.item_notes };
            if text.trim().is_empty() { notes.remove(key); } else { notes.insert(key.into(), text.trim().into()); }
        });
    }

    // ---------- unknown items ----------
    /// `new_group`: (name, farms, how to get it)
    pub fn classify(&mut self, raw: &str, group: &str, new_group: Option<(String, Vec<String>, String)>, vi: &str, stack: u32) {
        let mut ov = self.db.overrides.clone();
        let mut gid = group.to_string();
        if let Some((name, farms, how)) = new_group {
            gid = match slug(&name) { s if s.is_empty() => new_id("user_g"), s => format!("user_{s}") };
            ov.groups.retain(|g| g.id != gid);
            let how_to = farms.is_empty().then(|| HowTo { en: how.clone(), vi: how });
            ov.groups.push(Group { id: gid.clone(), en: name.clone(), vi: name, farms, derived: false, base: vec![], how_to });
        }
        ov.items.insert(format!("custom:{}", slug(raw)), OverrideItem { name: raw.into(), group: gid, vi: (!vi.trim().is_empty()).then(|| vi.trim().into()), stack: Some(stack) });
        apply_overrides(&mut self.db, ov);
        self.touch(Dirty::Overrides);
        self.resolve_all();
    }
    fn resolve_all(&mut self) {
        let changed: Vec<String> = { let db = &self.db; self.projects.iter_mut().filter_map(|p| resolve(db, p).then(|| p.id.clone())).collect() };
        for id in changed { self.touch(Dirty::Project(id)); }
    }

    // ---------- backup file ----------
    pub fn export(&self) -> String {
        json(&serde_json::json!({ "app": "mtr-check-list", "version": 1, "exportedAt": platform::now_iso(), "settings": self.set, "maps": self.maps, "projects": self.projects, "overrides": self.db.overrides }))
    }
    pub fn import_backup(&mut self, text: &str) -> Result<(), String> {
        let bad = || "File sao lưu không hợp lệ".to_string();
        let v: serde_json::Value = serde_json::from_str(text).map_err(|_| bad())?;
        if v["app"] != "mtr-check-list" { return Err(bad()); }
        // everything is read before anything is replaced
        let maps: Vec<GameMap> = serde_json::from_value(v["maps"].clone()).map_err(|_| bad())?;
        let projects: Vec<Project> = serde_json::from_value(v["projects"].clone()).map_err(|_| bad())?;
        if maps.is_empty() { return Err(bad()); }
        if let Ok(ov) = serde_json::from_value::<Overrides>(v["overrides"].clone()) { apply_overrides(&mut self.db, ov); self.touch(Dirty::Overrides); }
        for id in self.projects.iter().chain(&projects).map(|p| p.id.clone()).collect::<Vec<_>>() { self.touch(Dirty::Project(id)); }
        let theme = self.set.theme;
        self.set = read_settings(&v["settings"]);
        self.set.theme = theme;
        self.maps = maps;
        self.projects = projects;
        self.resolve_all();
        self.selected_map = self.maps.first().map(|m| m.id.clone());
        self.undo = None;
        self.fresh_view();
        self.touch(Dirty::Maps);
        self.touch(Dirty::Settings);
        self.repair_current(None);
        Ok(())
    }
}
fn json<T: serde::Serialize>(v: &T) -> String { serde_json::to_string_pretty(v).unwrap() }
fn read_settings(v: &serde_json::Value) -> Settings {
    // field by field: a value of the wrong type falls back alone
    let mut s = serde_json::to_value(Settings::default()).unwrap();
    for (k, x) in v.as_object().into_iter().flatten() {
        let old = s.get(k).cloned();
        if old.is_none() && k != "currentProject" { continue; }
        s[k] = x.clone();
        if serde_json::from_value::<Settings>(s.clone()).is_err() { s[k] = old.unwrap_or_default(); }
    }
    let mut s: Settings = serde_json::from_value(s).unwrap();
    if s.anim != "off" { s.anim = "full".into(); }
    if !["all", "none", "collecting", "done"].contains(&s.status_filter.as_str()) { s.status_filter = "all".into(); }
    s.mini_opacity = s.mini_opacity.clamp(0.35, 1.0);
    s
}
pub fn status_key(s: Status) -> &'static str { match s { Status::None => "none", Status::Collecting => "collecting", Status::Done => "done" } }
