//! The port is checked against results written by the TypeScript code of version 2 (tests-data/reference.json).
use crate::{core::*, i18n, model::*, store::*};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap() }
fn reference() -> Value { serde_json::from_str(include_str!("../tests-data/reference.json")).unwrap() }
const SAMPLE: &str = include_str!("../../docs/sample/material_list_2026-11-24_18.52.58.txt");
fn sample_project() -> Project {
    Project { id: "p".into(), name: "x".into(), schematic: String::new(), map_id: "m1".into(), created_at: String::new(), updated_at: String::new(), import_file: None, items: serde_json::from_value(reference()["items"].clone()).unwrap(), history: vec![] }
}
fn map() -> GameMap { GameMap { id: "m1".into(), name: "x".into(), owned_farms: ["tree_spruce", "sheep", "iron"].map(String::from).into(), ..Default::default() } }

#[test]
fn parses_like_v2() {
    let (name, rows) = parse_litematica(SAMPLE, "f.txt").unwrap();
    assert_eq!((name.as_str(), rows.len(), &rows[0]), ("AdventureTimeTreeHouse (Converted Sponge)", 198, &("Lime Wool".to_string(), 9201)));
    assert_eq!(parse_litematica("| Dirt | 5 | 5 | 0 |\r\n| Dirt | 1 | 1 | 0 |\r\n", "my_list.txt"), Some(("my_list".into(), vec![("Dirt".into(), 6)])));
    assert_eq!(parse_litematica("hello world", "a.txt"), None);
    let db = load_db(&root()).unwrap();
    let keys: Vec<Value> = rows.iter().map(|r| json!(db.names[&norm(&r.0)])).collect();
    assert_eq!(keys, reference()["items"].as_array().unwrap().iter().map(|i| i["key"].clone()).collect::<Vec<_>>());
}
#[test]
fn views_match_v2() {
    let (db, p, m, r) = (load_db(&root()).unwrap(), sample_project(), map(), reference());
    for (k, want) in r["views"].as_object().unwrap() {
        let part: Vec<&str> = k.split('|').collect();
        let set = Settings { sort: if part[0] == "qty" { Sort::Qty } else { Sort::Farm }, lang: Lang::En, status_filter: part[2].into(), ..Default::default() };
        let v = build_view(&db, &p, Some(&m), &set, part[1]);
        let g = |l: &[ViewGroup]| { let mut x: Vec<Value> = l.iter().map(|g| json!([g.key, g.types, g.done, g.qty, g.items.len()])).collect(); x.sort_by_key(|v| v[0].as_str().unwrap().to_string()); x };
        let got = json!({ "a": g(&v.farm_owned), "b": g(&v.farm_missing), "c": g(&v.not_farmable), "d": g(&v.done), "n": [v.missing_types, v.missing_qty, v.done_count],
            "order": v.farm_missing.iter().map(|g| if set.sort == Sort::Qty { g.qty } else { g.types as u64 }).collect::<Vec<_>>() });
        assert_eq!(&got, want, "{k}");
    }
}
#[test]
fn recipes_and_numbers_match_v2() {
    let (db, p, r) = (load_db(&root()).unwrap(), sample_project(), reference());
    let obj = |b: &Bag| Value::Object(b.0.iter().map(|(k, n)| (k.clone(), json!(n))).collect());
    for (i, it) in p.items.iter().enumerate() {
        assert_eq!(obj(&raw_materials(&db, &it.key, it.total).0), r["raws"][&it.key], "{}", it.key);
        assert_eq!(json!(format_qty(it.total, db.stack(&it.key))), r["qty"][i]);
    }
    let (need, miss) = group_raw(&db, p.items.iter());
    assert_eq!((obj(&need), obj(&miss)), (r["need"].clone(), r["miss"].clone()));
    let q = project_qty(&p);
    assert_eq!((json!(q.0), json!(q.1), json!(pct(ratio(q)))), (r["have"].clone(), r["total"].clone(), r["pct"].clone()));
    let mut plan: Vec<(String, bool, u64, usize)> = farm_plan(&db, [&p].into_iter(), &map()).into_iter().map(|x| (x.farm, x.owned, x.units, x.items.len())).collect();
    plan.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    assert_eq!(json!(plan), r["plan"]);
    assert_eq!([num(9201), num(12), pct(0.9999), pct(1.0), approx_shulkers(6630, 64)], ["9 201", "12", "99.9%", "100%", " ≈ 3.8 shulker"]);
}
#[test]
fn store_edits_undo_and_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!("mtr-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("database")).unwrap();
    for f in std::fs::read_dir(root().join("database")).unwrap().flatten() { std::fs::copy(f.path(), dir.join("database").join(f.file_name())).unwrap(); }
    std::fs::create_dir_all(dir.join("data")).unwrap();
    // odd values from other versions fall back one by one
    std::fs::write(dir.join("data/app.json"), r#"{"lang":"vi","theme":"unknown","anim":"lite","sort":7,"miniOpacity":"x","reverse":true}"#).unwrap();
    let mut s = Store::load(dir.clone()).unwrap();
    assert_eq!((s.set.lang, s.set.theme, s.set.anim.as_str(), s.set.sort, s.set.reverse, s.set.mini_opacity), (Lang::Vi, Theme::Light, "full", Sort::Farm, true, 1.0));
    let m = s.maps[0].id.clone();
    s.import("Test", &[("Dirt".into(), 100), ("Lime Wool".into(), 640), ("Thing".into(), 3)], "", &m, None);
    s.set_collected("dirt", 40);
    assert_eq!(s.current().unwrap().items[0].status, Status::Collecting);
    assert!(s.undo.is_none());
    s.set_collected("dirt", 100);
    assert_eq!(s.current().unwrap().items[0].status, Status::Done);
    s.run_undo();
    assert_eq!((s.current().unwrap().items[0].status, s.current().unwrap().items[0].collected), (Status::Collecting, 40));
    s.set_status(&["dirt".into(), "lime_wool".into()], Status::Done);
    s.toggle_farm(&m, "sheep");
    s.run_undo();
    assert!(!s.maps[0].owns("sheep"));
    s.toggle_farm(&m, "sheep");
    s.set_note(&m, true, "sheep", " X 1 ");
    s.classify("Thing", "", Some(("Nhóm lạ".into(), vec![], "đào".into())), "Đồ", 16);
    assert_eq!(s.current().unwrap().items[2].key, "custom:thing");
    let backup = s.export();
    s.flush();
    assert!(s.error.is_none() && s.save_in().is_none());
    let mut s = Store::load(dir.clone()).unwrap();
    let p = s.current().unwrap();
    assert_eq!((count(p, Status::Done), p.items[2].key.as_str(), p.history.len(), s.db.stack("custom:thing")), (2, "custom:thing", 1, 16));
    assert_eq!((s.maps[0].owns("sheep"), s.maps[0].farm_notes["sheep"].as_str(), s.db.group("user_nhom_la").unwrap().vi.as_str()), (true, "X 1", "Nhóm lạ"));
    let id = p.id.clone();
    s.duplicate(&id);
    s.delete_project(&id);
    assert_eq!((s.projects.len(), s.current().unwrap().name.as_str()), (1, "Test (2)"));
    assert!(s.import_backup("{}").is_err());
    assert_eq!(s.projects.len(), 1);
    s.import_backup(&backup).unwrap();
    s.flush();
    assert_eq!(Store::load(dir.clone()).unwrap().projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Test"]);
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn every_text_key_exists() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = [src.clone(), src.join("screens")].into_iter().flat_map(|d| std::fs::read_dir(d).unwrap().flatten()).filter(|e| e.path().is_file());
    for e in files {
        let src = std::fs::read_to_string(e.path()).unwrap();
        for call in ["tr(\"", "t(lang, \"", "hint(\""] {
            for part in src.split(call).skip(1) {
                let key = part.split('"').next().unwrap();
                assert!(key.contains(['(', '\\']) || i18n::STRINGS.iter().any(|s| s.0 == key), "{key} in {:?}", e.file_name());
            }
        }
    }
}
