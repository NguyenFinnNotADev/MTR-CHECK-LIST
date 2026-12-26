import { fold, groupName, itemName } from './db';
import { addInto, rawMaterials } from './raw';
import { missingQty } from './state';
import type { Db, DbGroup, GameMap, Lang, Project, ProjectItem, SortMode, Status } from './types';

export interface ViewGroup {
  key: string; // group id, plus "#nf" for the non-farmable half of a derived group
  group: DbGroup;
  farmable: boolean;
  farms: string[];
  ownedFarms: string[];
  items: ProjectItem[];
  totalQty: number;
  /** the same group over the whole build, finished items included: what the list is sorted by */
  whole: { types: number; done: number; qty: number };
}
export interface View {
  /** farmOwned: at least one of the group's farms stands on this map */
  missing: { farmOwned: ViewGroup[]; farmNotOwned: ViewGroup[]; nonFarmable: ViewGroup[]; unclassified: ProjectItem[] };
  owned: ViewGroup[];
  ownedCount: number;
  /** items per status, ignoring search / filter */
  counts: Record<Status | 'all', number>;
  /** counts of what is currently shown (after search / filter) */
  visibleMissingTypes: number;
  visibleMissingQty: number;
}

const UNKNOWN_GROUP: DbGroup = { id: '?', en: 'Unclassified', vi: 'Chưa phân loại', farms: [], derived: false, base: [], howTo: null };

function itemFarm(db: Db, it: ProjectItem): { group: DbGroup; farmable: boolean; farms: string[] } | null {
  const d = db.items.get(it.key);
  if (!d) return null;
  const g = db.groups.get(d.group) ?? UNKNOWN_GROUP;
  if (g.derived) return { group: g, farmable: !!d.farmable, farms: d.farms ?? [] };
  return { group: g, farmable: g.farms.length > 0, farms: g.farms };
}

export function matchesSearch(db: Db, it: ProjectItem, q: string): boolean {
  if (!q) return true;
  const f = fold(q);
  const d = db.items.get(it.key);
  return [it.name, d?.en, d?.vi].some(s => s && fold(s).includes(f));
}

function buildGroups(db: Db, items: ProjectItem[], map: GameMap | undefined): Map<string, ViewGroup> {
  const owned = new Set(map?.ownedFarms ?? []);
  const out = new Map<string, ViewGroup>();
  for (const it of items) {
    const f = itemFarm(db, it);
    if (!f) continue;
    const key = f.group.derived && !f.farmable ? `${f.group.id}#nf` : f.group.id;
    let vg = out.get(key);
    if (!vg) {
      vg = { key, group: f.group, farmable: f.farmable, farms: [], ownedFarms: [], items: [], totalQty: 0, whole: { types: 0, done: 0, qty: 0 } };
      out.set(key, vg);
    }
    for (const fid of f.farms) if (!vg.farms.includes(fid)) vg.farms.push(fid);
    vg.items.push(it);
    vg.totalQty += it.total;
  }
  for (const vg of out.values()) vg.ownedFarms = vg.farms.filter(f => owned.has(f));
  return out;
}

/** Sorts by `whole`, so groups keep their place while items get done. */
function sortView(db: Db, groups: ViewGroup[], mode: SortMode, reverse: boolean, lang: Lang): ViewGroup[] {
  const nameOf = (g: ViewGroup) => groupName(g.group, lang).main;
  const cmp = (a: ViewGroup, b: ViewGroup) => {
    if (mode === 'farm') {
      return b.whole.types - a.whole.types || b.whole.qty - a.whole.qty || nameOf(a).localeCompare(nameOf(b));
    }
    if (mode === 'qty') return b.whole.qty - a.whole.qty || nameOf(a).localeCompare(nameOf(b));
    return nameOf(a).localeCompare(nameOf(b), lang === 'en' ? 'en' : 'vi');
  };
  const itemCmp = (a: ProjectItem, b: ProjectItem) => {
    if (mode === 'name') {
      const na = itemName(db, a.key, a.name, lang).main, nb = itemName(db, b.key, b.name, lang).main;
      return na.localeCompare(nb, lang === 'en' ? 'en' : 'vi');
    }
    return b.total - a.total;
  };
  const sign = reverse ? -1 : 1;
  for (const g of groups)
    g.items.sort((a, b) => sign * itemCmp(a, b));
  return groups.sort((a, b) => sign * cmp(a, b));
}

export function buildView(
  db: Db, p: Project, map: GameMap | undefined,
  opts: { sort: SortMode; reverse: boolean; lang: Lang; search: string; filter: Status | 'all' },
): View {
  const visible = p.items.filter(it => matchesSearch(db, it, opts.search) && (opts.filter === 'all' || it.status === opts.filter));
  const notDone = visible.filter(i => i.status !== 'done');
  const done = visible.filter(i => i.status === 'done');
  const whole = buildGroups(db, p.items, map);
  const groups = (items: ProjectItem[]) => [...buildGroups(db, items, map).values()].map(g => {
    const w = whole.get(g.key)!;
    return { ...g, whole: { types: w.items.length, done: w.items.filter(i => i.status === 'done').length, qty: w.totalQty } };
  });
  const missingGroups = sortView(db, groups(notDone), opts.sort, opts.reverse, opts.lang);
  const ownedGroups = sortView(db, groups(done), opts.sort, opts.reverse, opts.lang);
  const count = (s: Status) => p.items.filter(i => i.status === s).length;
  return {
    missing: {
      farmOwned: missingGroups.filter(g => g.farmable && g.ownedFarms.length),
      farmNotOwned: missingGroups.filter(g => g.farmable && !g.ownedFarms.length),
      nonFarmable: missingGroups.filter(g => !g.farmable),
      unclassified: notDone.filter(i => !db.items.has(i.key)),
    },
    owned: ownedGroups,
    ownedCount: done.length,
    counts: { all: p.items.length, none: count('none'), collecting: count('collecting'), done: count('done') },
    visibleMissingTypes: notDone.length,
    visibleMissingQty: notDone.reduce((s, i) => s + missingQty(i), 0),
  };
}

/** Raw base totals for a group: needed (whole totals) and still missing. */
export function groupRawTotals(db: Db, items: ProjectItem[]) {
  const need = new Map<string, number>(), miss = new Map<string, number>();
  for (const it of items) {
    if (!db.items.has(it.key)) continue;
    addInto(need, rawMaterials(db, it.key, it.total));
    addInto(miss, rawMaterials(db, it.key, missingQty(it)));
  }
  return { need, miss };
}

/** Blocks gathered so far; an item marked done counts in full. */
export function projectQty(p: Project) {
  let have = 0, total = 0;
  for (const i of p.items) { total += i.total; have += i.status === 'done' ? i.total : Math.min(i.collected, i.total); }
  return { have, total, ratio: total ? have / total : 0 };
}
