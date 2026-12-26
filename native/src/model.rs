//! Data types. The JSON field names are those of versions 1 and 2, so old `data\` folders load unchanged.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Status { None, Collecting, Done }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang { En, Vi, Duo }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort { Farm, Qty, Name }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme { Light, Dark, McLight, McDark, Glass }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub key: String, // item id, or "?<raw name>" when unresolved
    pub name: String,
    pub total: u64,
    pub status: Status,
    pub collected: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint { pub date: String, pub done_types: usize, pub total_types: usize, pub missing_qty: u64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub schematic: String,
    pub map_id: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_file: Option<String>,
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<HistoryPoint>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMap {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub owned_farms: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub item_notes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub farm_notes: BTreeMap<String, String>,
}
impl GameMap {
    pub fn owns(&self, farm: &str) -> bool { self.owned_farms.iter().any(|f| f == farm) }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Bounds { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

/// Every field falls back on its own, so one odd value never resets the others.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(deserialize_with = "lenient")]
    pub lang: Lang,
    #[serde(deserialize_with = "lenient")]
    pub theme: Theme,
    #[serde(deserialize_with = "lenient")]
    pub sort: Sort,
    pub reverse: bool,
    pub current_project: Option<String>,
    pub owned_collapsed: bool,
    pub status_filter: String, // "all" or a status
    pub hide_main_on_mini: bool,
    pub mini_on_top: bool,
    pub mini_opacity: f32,
    pub mini_bounds: Option<Bounds>,
    pub anim: String, // "full" or "off"
    pub mc_sound: bool,
    pub materials_dir: Option<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: Lang::Duo, theme: Theme::Light, sort: Sort::Farm, reverse: false, current_project: None, owned_collapsed: false,
            status_filter: "all".into(), hide_main_on_mini: false, mini_on_top: true, mini_opacity: 1.0, mini_bounds: None,
            anim: "full".into(), mc_sound: true, materials_dir: None,
        }
    }
}
pub trait Fallback { const FALLBACK: Self; }
impl Fallback for Lang { const FALLBACK: Self = Lang::Duo; }
impl Fallback for Theme { const FALLBACK: Self = Theme::Light; }
impl Fallback for Sort { const FALLBACK: Self = Sort::Farm; }
fn lenient<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned + Fallback>(d: D) -> Result<T, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or(T::FALLBACK))
}

// ---------- game database ----------
#[derive(Clone, Debug, Deserialize)]
pub struct DbItem {
    pub id: String,
    pub en: String,
    pub vi: Option<String>,
    pub stack: u32,
    pub group: String,
    #[serde(default)]
    pub farmable: bool, // derived groups only
    #[serde(default)]
    pub farms: Vec<String>, // derived groups only
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HowTo { pub en: String, pub vi: String }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub en: String,
    pub vi: String,
    #[serde(default)]
    pub farms: Vec<String>,
    #[serde(default)]
    pub derived: bool,
    #[serde(default)]
    pub base: Vec<String>,
    #[serde(default)]
    pub how_to: Option<HowTo>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Farm {
    pub id: String,
    pub en: String,
    pub vi: String,
    #[serde(default)]
    pub produces: Vec<String>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Recipe {
    pub n: u64,
    #[serde(rename = "in")]
    pub input: BTreeMap<String, u64>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OverrideItem {
    pub name: String,
    pub group: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vi: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack: Option<u32>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Overrides {
    #[serde(default)]
    pub items: BTreeMap<String, OverrideItem>,
    #[serde(default)]
    pub groups: Vec<Group>,
}

pub struct Db {
    pub items: HashMap<String, DbItem>,
    pub groups: Vec<Group>, // file order, user groups last
    pub farms: Vec<Farm>,
    pub recipes: HashMap<String, Recipe>,
    pub names: HashMap<String, String>, // normalised EN / VI name → item id
    pub base: HashSet<String>,
    pub overrides: Overrides,
    pub info: String,
}
impl Db {
    pub fn group(&self, id: &str) -> Option<&Group> { self.groups.iter().find(|g| g.id == id) }
    pub fn farm(&self, id: &str) -> Option<&Farm> { self.farms.iter().find(|f| f.id == id) }
    pub fn stack(&self, key: &str) -> u64 { self.items.get(key).map_or(64, |i| i.stack as u64) }
}
