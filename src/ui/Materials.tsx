import { Fragment, memo, useEffect, useMemo, useRef, useState } from 'react';
import { animOn, isMc, tweenNumber, usePop, usePresence } from './motion';
import { farmName, groupName, itemName } from '../core/db';
import { formatQty, num, pct, shulkers } from '../core/format';
import { isCraftable, rawMaterials, rawTree, type RawNode } from '../core/raw';
import { missingQty, progress } from '../core/state';
import { isGlass } from '../core/types';
import type { Db, GameMap, Lang, Project, ProjectItem, SortMode, Status } from '../core/types';
import { buildView, groupRawTotals, projectQty, type ViewGroup } from '../core/view';
import { t } from '../i18n';
import { useLang, usePick, useStore } from '../store';
import { ClassifyDialog, Confirm, Dialog, Prompt } from './Dialogs';
import { Glide } from './Glide';
import { Bar } from './Bar';
import { Icon, Slot, UiIcon } from './Icon';
import { useLens } from './lens';
import { SearchBox } from './SearchBox';

const stackOf = (db: Db, key: string) => db.items.get(key)?.stack ?? 64;

/** Tick a row; with Shift, everything between it and the last ticked row. */
let anchor: string | null = null;
function pickRow(key: string, range: boolean) {
  const { selected, setSelected } = useStore.getState();
  const keys = [...document.querySelectorAll<HTMLElement>('.row[data-key]')].map(r => r.dataset.key!);
  const from = anchor ? keys.indexOf(anchor) : -1, to = keys.indexOf(key);
  if (range && from >= 0) setSelected([...new Set([...selected, ...keys.slice(Math.min(from, to), Math.max(from, to) + 1)])]);
  else setSelected(selected.includes(key) ? selected.filter(k => k !== key) : [...selected, key]);
  anchor = key;
}

const STATUSES: Status[] = ['none', 'collecting', 'done'];

export const Materials = memo(function Materials({ project }: { project: Project }) {
  const { db, maps, settings, search, setSearch, setSettings, openMini, closedGroups, closeGroups, selected, setSelected, setItemStatus } = usePick('db', 'maps', 'settings', 'search', 'setSearch', 'setSettings', 'openMini', 'closedGroups', 'closeGroups', 'selected', 'setSelected', 'setItemStatus');
  const lang = settings.lang;
  const map = maps.find(m => m.id === project.mapId);
  const view = useMemo(
    () => buildView(db!, project, map, { sort: settings.sort, reverse: settings.reverse, lang, search, filter: settings.statusFilter }),
    [db, project, map, settings.sort, settings.reverse, lang, search, settings.statusFilter],
  );
  const [classify, setClassify] = useState<string | null>(null);
  const { have, total, ratio } = projectQty(project);
  const sorts: [SortMode, Parameters<typeof t>[1]][] = [['farm', 'sortFarm'], ['qty', 'sortQty'], ['name', 'sortName']];
  const { unclassified } = view.missing;
  const sections = ([
    ['farmOwned', 'plan', view.missing.farmOwned], ['farmNotOwned', 'build', view.missing.farmNotOwned], ['nonFarmable', 'nonfarm', view.missing.nonFarmable],
  ] as const).filter(s => s[2].length > 0);
  const missing = sections.flatMap(s => s[2]);
  const empty = !missing.length && !unclassified.length && !view.owned.length;
  const allKeys = [...missing.map(g => g.key), ...view.owned.map(g => `o-${g.key}`)];
  const allClosed = allKeys.every(k => closedGroups[k]);
  const head = useRef<HTMLDivElement>(null);
  useLens(head, isGlass(settings.theme));

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (document.querySelector('.overlay')) return;
      const typing = e.target instanceof HTMLInputElement && e.target.type === 'text';
      const s = useStore.getState();
      if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); head.current?.querySelector('input')?.focus(); }
      else if (e.ctrlKey && e.key.toLowerCase() === 'z' && !typing && s.undo) { e.preventDefault(); s.undo.run(); }
      else if (e.key === 'Escape' && !typing && s.selected.length) s.setSelected([]);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const jump = (key: string) => {
    closeGroups([key], false);
    requestAnimationFrame(() => document.getElementById(`g-${key}`)?.scrollIntoView({ block: 'start' }));
  };
  // the index shows the number the list is sorted by
  const byQty = settings.sort === 'qty';

  return (
    <>
      <div className="head" ref={head}>
      <header className="top">
        <div className="titlerow">
          <h1 title={project.name}>{project.name}</h1>
          <span className="pill">{map?.name ?? '—'}</span>
          <button className="btn" onClick={() => void openMini()}><UiIcon name="mini" />{t(lang, 'miniBtn')}</button>
          <ProjectMenu project={project} />
        </div>
        <div className="prog">
          <CountUp value={Math.floor(ratio * 1000)} fmt={v => `${v / 10}%`} />
          <Bar className="bar" value={ratio} />
          <span>{num(have)} / {num(total)} {t(lang, 'blocks')} · {view.counts.done} / {view.counts.all} {t(lang, 'types')}</span>
        </div>
      </header>
      <div className="tools">
        <SearchBox lang={lang} value={search} onChange={setSearch} placeholder={t(lang, 'search')} />
        <Glide className="seg">
          {(['all', ...STATUSES] as const).map(f => (
            <button key={f} className={settings.statusFilter === f ? 'on' : ''} onClick={() => setSettings({ statusFilter: f })}>{t(lang, f)} <em>{view.counts[f]}</em></button>
          ))}
        </Glide>
        <div className="sortbox">
          <select value={settings.sort} title={t(lang, 'sortBy')} aria-label={t(lang, 'sortBy')} onChange={e => setSettings({ sort: e.target.value as SortMode })}>
            {sorts.map(([m, k]) => <option key={m} value={m}>{t(lang, k)}</option>)}
          </select>
          <button className={`btn ${settings.reverse ? 'on' : ''}`} title={t(lang, 'reverse')} aria-label={t(lang, 'reverse')} aria-pressed={settings.reverse} onClick={() => setSettings({ reverse: !settings.reverse })}><UiIcon name="sort" size={16} /></button>
        </div>
      </div>
      </div>
      <div className="listwrap">
        <div className="scroll">
          {empty && <div className="empty"><p>{t(lang, 'noResults')}</p></div>}
          {!empty && (
            <div className="zone">
              {view.visibleMissingTypes > 0 && <>{t(lang, 'zoneMissing')} <em>{view.visibleMissingTypes} {t(lang, 'types')} · {num(view.visibleMissingQty)} {t(lang, 'blocks')}</em></>}
              {!search && <button className="link" onClick={() => closeGroups(allKeys, !allClosed)}>{t(lang, allClosed ? 'expandAll' : 'collapseAll')}</button>}
            </div>
          )}
          {sections.map(([title, icon, groups]) => (
            <Fragment key={title}>
              <div className="sub"><UiIcon name={icon} size={16} />{t(lang, title)} · {groups.length} {t(lang, 'groupsN')}</div>
              {groups.map(g => <GroupCard key={g.key} g={g} map={map} />)}
            </Fragment>
          ))}
          {unclassified.length > 0 && (
            <>
              <div className="sub"><UiIcon name="unknown" size={16} />{t(lang, 'unclassified')}</div>
              <div className="group">
                {unclassified.map(it => (
                  <div key={it.key} className="row plain" style={{ cursor: 'default' }}>
                    <Slot id={it.key} name={it.name} />
                    <div className="nm"><b>{it.name}</b></div>
                    <div className="qty">{num(it.total)}</div>
                    <button className="btn" onClick={() => setClassify(it.name)}>{t(lang, 'classify')}</button>
                  </div>
                ))}
              </div>
            </>
          )}
          {view.owned.length > 0 && <OwnedZone groups={view.owned} count={view.ownedCount} map={map} />}
        </div>
        {missing.length > 1 && <nav className="toc" aria-label={t(lang, 'jumpTo')}>
          {sections.map(([title, , groups]) => (
            <Fragment key={title}>
              <div className="lbl">{t(lang, title)}<em>{t(lang, byQty ? 'blocks' : 'doneOfTypes')}</em></div>
              {groups.map(g => <button key={g.key} onClick={() => jump(g.key)}><span>{groupName(g.group, lang).main}</span><em>{byQty ? num(g.whole.qty) : `${g.whole.done}/${g.whole.types}`}</em></button>)}
            </Fragment>
          ))}
        </nav>}
      </div>
      {selected.length > 0 && (
        <div className="bulk" role="toolbar">
          <b>{selected.length} {t(lang, 'selectedN')}</b>
          {STATUSES.map(s => <button key={s} className="btn" onClick={() => { setItemStatus(selected, s); setSelected([]); }}>{t(lang, s)}</button>)}
          <button className="link" onClick={() => setSelected([])}>{t(lang, 'clearSelection')}</button>
        </div>
      )}
      {classify && <ClassifyDialog rawName={classify} onClose={() => setClassify(null)} />}
    </>
  );
});

function OwnedZone({ groups, count, map }: { groups: ViewGroup[]; count: number; map?: GameMap }) {
  const { settings, setSettings, search } = usePick('settings', 'setSettings', 'search');
  const lang = settings.lang;
  // searching or filtering for finished items always shows them
  const collapsed = settings.ownedCollapsed && !search && settings.statusFilter !== 'done';
  const sample = groups.flatMap(g => g.items).slice(0, 8);
  return (
    <>
      <button className="ownedbar" aria-expanded={!collapsed} onClick={() => setSettings({ ownedCollapsed: !collapsed })}>
        <UiIcon name="owned" size={22} />{t(lang, 'zoneOwned')} · {count} {t(lang, 'types')}
        <span className="ics">{sample.map(i => <Icon key={i.key} id={i.key} name={i.name} />)}</span>
        <span className="tl">{t(lang, collapsed ? 'expand' : 'collapse')}</span>
      </button>
      {!collapsed && <div className="owned-zone" style={{ display: 'contents' }}>{groups.map(g => <GroupCard key={`o-${g.key}`} g={g} map={map} owned />)}</div>}
    </>
  );
}

function ProjectMenu({ project }: { project: Project }) {
  const { settings, maps, renameProject, moveProject, duplicate, reset, deleteProject } = usePick('settings', 'maps', 'renameProject', 'moveProject', 'duplicate', 'reset', 'deleteProject');
  const lang = settings.lang;
  const [open, setOpen] = useState(false);
  const [dlg, setDlg] = useState<null | 'rename' | 'reset' | 'delete' | 'move' | 'history'>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const out = (e: PointerEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === 'Escape') setOpen(false); };
    window.addEventListener('pointerdown', out);
    window.addEventListener('keydown', esc);
    return () => { window.removeEventListener('pointerdown', out); window.removeEventListener('keydown', esc); };
  }, [open]);
  const go = (d: typeof dlg) => { setOpen(false); setDlg(d); };
  return (
    <div className="menu" ref={box}>
      <button className="btn" onClick={() => setOpen(!open)} aria-label="menu" aria-expanded={open}><UiIcon name="menu" /></button>
      {open && (
        <div className="menu-list">
          <button onClick={() => go('history')}><UiIcon name="history" />{t(lang, 'history')}</button>
          <button onClick={() => go('rename')}><UiIcon name="rename" />{t(lang, 'rename')}</button>
          <button onClick={() => go('move')}><UiIcon name="maps" />{t(lang, 'changeMap')}</button>
          <button onClick={() => { setOpen(false); duplicate(project.id); }}><UiIcon name="duplicate" />{t(lang, 'duplicate')}</button>
          <button onClick={() => go('reset')}><UiIcon name="reset" />{t(lang, 'reset')}</button>
          <button onClick={() => go('delete')} className="danger"><UiIcon name="delete" />{t(lang, 'delete')}</button>
        </div>
      )}
      {dlg === 'history' && <HistoryDialog project={project} onClose={() => setDlg(null)} />}
      {dlg === 'rename' && <Prompt lang={lang} title={t(lang, 'rename')} initial={project.name} onOk={v => renameProject(project.id, v)} onClose={() => setDlg(null)} />}
      {dlg === 'reset' && <Confirm lang={lang} text={t(lang, 'confirmReset')} yes={t(lang, 'reset')} onYes={() => reset(project.id)} onClose={() => setDlg(null)} />}
      {dlg === 'delete' && <Confirm lang={lang} text={t(lang, 'confirmDeleteProject')} onYes={() => deleteProject(project.id)} onClose={() => setDlg(null)} />}
      {dlg === 'move' && (
        <Dialog title={t(lang, 'changeMap')} onClose={() => setDlg(null)}>
          {maps.map(m => (
            <button key={m.id} className={`btn ${m.id === project.mapId ? 'on' : ''}`} onClick={() => { moveProject(project.id, m.id); setDlg(null); }}>{m.name}</button>
          ))}
          <div className="acts"><button className="btn" onClick={() => setDlg(null)}>{t(lang, 'cancel')}</button></div>
        </Dialog>
      )}
    </div>
  );
}

const GroupCard = memo(function GroupCard({ g, map, owned }: { g: ViewGroup; map?: GameMap; owned?: boolean }) {
  const { db, toggleGroup, toggleFarm, closeGroups } = usePick('db', 'toggleGroup', 'toggleFarm', 'closeGroups');
  const [askFarm, setAskFarm] = useState<string | null>(null);
  const lang = useLang();
  const name = groupName(g.group, lang);
  const derived = g.group.derived;
  const hasRaw = g.items.some(i => isCraftable(db!, i.key));
  const id = (owned ? 'o-' : '') + g.key;
  const closed = useStore(s => !!s.closedGroups[id] && !s.search); // search results are never hidden
  const rawOpen = useStore(s => !!s.openGroups[id]);
  const open = !closed && rawOpen;
  const body = usePresence(!closed, 240);
  const asked = askFarm ? db!.farms.get(askFarm) : undefined;
  const askedOwned = !!askFarm && !!map?.ownedFarms.includes(askFarm);
  return (
    <section className="group" id={`g-${id}`}
      // size used while the card is off screen: header + rows
      style={{ containIntrinsicSize: `auto ${42 + (closed ? 0 : g.items.length * 49)}px` }}>
      <div className="ghead" onClick={() => closeGroups([id], !closed)}>
        <button className="gname" aria-expanded={!closed}><UiIcon name="chevron" size={16} /><b>{name.main}</b></button>
        {name.sub && <span className="gsub">{name.sub}</span>}
        {g.farmable && derived && g.farms.length > 2 ? (
          <span className={`farm ${g.ownedFarms.length === g.farms.length ? 'ok' : ''}`}
            title={g.farms.map(fid => { const f = db!.farms.get(fid); return `${map?.ownedFarms.includes(fid) ? '✔ ' : '• '}${f ? farmName(f, lang) : fid}`; }).join('\n')}>
            <UiIcon name="raw" size={14} />{t(lang, 'byRawMaterials')} · {g.ownedFarms.length}/{g.farms.length} farm
          </span>
        ) : g.farmable ? g.farms.map(fid => {
          const f = db!.farms.get(fid);
          if (!f) return null;
          const has = map?.ownedFarms.includes(fid);
          return (
            <button key={fid} className={`farm ${has ? 'ok' : ''}`} title={map?.farmNotes?.[fid] ? `📍 ${map.farmNotes[fid]}` : map?.name}
              onClick={e => { e.stopPropagation(); if (map) setAskFarm(fid); }}>
              {has && <UiIcon name="owned" size={14} />}{farmName(f, lang)}{has ? ` · ${t(lang, 'owned')}` : ''}
            </button>
          );
        }) : (
          <>
            <span className="farm no"><UiIcon name="nofarm" size={14} />{t(lang, 'noFarm')}</span>
            {!derived && g.group.howTo && <span className="howto">{lang === 'en' ? g.group.howTo.en : g.group.howTo.vi}</span>}
          </>
        )}
        <span className="cnt">{t(lang, 'done')} {g.whole.done}/{g.whole.types} {t(lang, 'types')} · {num(g.whole.qty)} {t(lang, 'blocks')}</span>
        {hasRaw && <button className={`btn rawbtn ${open ? 'on' : ''}`} title={t(lang, 'groupRaw')} aria-label={t(lang, 'groupRaw')} aria-pressed={open}
          onClick={e => { e.stopPropagation(); closeGroups([id], false); if (!closed || !rawOpen) toggleGroup(id); }}><UiIcon name="raw" size={16} /></button>}
      </div>
      {asked && map && (
        <Confirm lang={lang} safe text={`${farmName(asked, lang)}: ${t(lang, askedOwned ? 'farmAskNotOwned' : 'farmAskOwned')} ${map.name}.`}
          yes={t(lang, askedOwned ? 'unmarkOwned' : 'markOwned')} onYes={() => toggleFarm(map.id, asked.id)} onClose={() => setAskFarm(null)} />
      )}
      {body.mounted && <div className={`gbody ${body.closing ? 'closing' : ''}`}>
      {open && <GroupRaw items={g.items} />}
      {g.items.map((it, i) => <ItemRow key={it.key} it={it} map={map} idx={i} />)}
      </div>}
    </section>
  );
});

function GroupRaw({ items }: { items: ProjectItem[] }) {
  const { db } = usePick('db');
  const lang = useLang();
  const { need, miss } = useMemo(() => groupRawTotals(db!, items), [db, items]);
  const totalNeed = [...need.values()].reduce((a, b) => a + b, 0);
  const totalMiss = [...miss.values()].reduce((a, b) => a + b, 0);
  const pct = totalNeed ? 1 - totalMiss / totalNeed : 1;
  return (
    <div className="gtotal">
      <span className="gl"><UiIcon name="raw" size={16} />{t(lang, 'groupRaw')}</span>
      {[...need].sort((a, b) => b[1] - a[1]).map(([id, n]) => {
        const nm = itemName(db!, id, id, lang).main;
        const m = miss.get(id) ?? 0;
        return (
          <span key={id} className="chip">
            <Icon id={id} name={nm} />{num(n)} {nm}
            <small>· {t(lang, 'stillMissing')} {num(m)}{shulkers(m, stackOf(db!, id)) >= 0.1 ? ` ≈ ${shulkers(m, stackOf(db!, id))} shulker` : ''}</small>
          </span>
        );
      })}
      <Bar value={pct} /><span className="muted">{Math.round(pct * 100)}%</span>
    </div>
  );
}

const ItemRow = memo(function ItemRow({ it, map, idx = 0 }: { it: ProjectItem; map?: GameMap; idx?: number }) {
  const { db, toggleItem, setItemStatus, setItemNote } = usePick('db', 'toggleItem', 'setItemStatus', 'setItemNote');
  const open = useStore(s => !!s.openItems[it.key]);
  const picked = useStore(s => s.selected.includes(it.key));
  const celebrate = useStore(s => it.status === 'done' && s.justDone?.key === it.key && Date.now() - s.justDone.at < 1500);
  const lang = useLang();
  const [editNote, setEditNote] = useState(false);
  const panel = usePresence(open, 220);
  const slot = useRef<HTMLDivElement>(null);
  usePop(slot, it.collected);
  // finished rows slide away first, then move to the owned zone
  const [leaving, setLeaving] = useState(false);
  useEffect(() => setLeaving(false), [it.status]);
  const toggleDone = () => {
    if (leaving) return;
    if (it.status === 'done') setItemStatus(it.key, it.collected > 0 ? 'collecting' : 'none');
    else if (animOn() && !isMc()) {
      setLeaving(true);
      const build = useStore.getState().settings.currentProject;
      setTimeout(() => { if (useStore.getState().settings.currentProject === build) setItemStatus(it.key, 'done'); }, 420);
    }
    else setItemStatus(it.key, 'done');
  };
  const name = itemName(db!, it.key, it.name, lang);
  const stack = stackOf(db!, it.key);
  const sub = formatQty(it.total, stack);
  const p = progress(it);
  const done = it.status === 'done';
  const note = map?.itemNotes?.[it.key];
  return (
    <div className={`row ${it.status} ${open ? 'open' : ''} ${picked ? 'picked' : ''} ${celebrate ? 'celebrate' : ''} ${leaving ? 'leaving' : ''}`} style={{ '--i': Math.min(idx, 16) } as React.CSSProperties}
      data-key={it.key} tabIndex={0} aria-label={name.main}
      onClick={e => { if (e.ctrlKey || e.shiftKey) pickRow(it.key, e.shiftKey); else toggleItem(it.key); }}
      onKeyDown={e => {
        if (e.target !== e.currentTarget) return;
        if (e.key === 'Enter') { e.preventDefault(); toggleItem(it.key); }
        else if (e.key === ' ') { e.preventDefault(); pickRow(it.key, e.shiftKey); }
        else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
          e.preventDefault();
          const rows = [...document.querySelectorAll<HTMLElement>('.row[data-key]')];
          rows[rows.indexOf(e.currentTarget) + (e.key === 'ArrowDown' ? 1 : -1)]?.focus();
        }
      }}>
      <input type="checkbox" className="pick" checked={picked} title={t(lang, 'selectHint')} aria-label={`${t(lang, 'selectItem')}: ${name.main}`}
        onClick={e => e.stopPropagation()} onChange={e => pickRow(it.key, (e.nativeEvent as MouseEvent).shiftKey)} />
      <div className="slotwrap" ref={slot}><Slot id={it.key} name={it.name} />{celebrate && <span className="burst">{Array.from({ length: 8 }, (_, k) => <i key={k} />)}</span>}</div>
      <div className="nm">
        <b title={name.main}>{name.main}
          {map && <button className={`notebtn ${note ? 'has' : ''}`} title={t(lang, 'itemNoteTitle')}
            onClick={e => { e.stopPropagation(); setEditNote(true); }}><UiIcon name="note" size={14} /></button>}
        </b>
        {name.sub && <small>{name.sub}</small>}
        {note && <small className="note"><UiIcon name="note" size={12} />{note}</small>}
        {editNote && map && (
          <span onClick={e => e.stopPropagation()}>
            <Prompt lang={lang} title={`${t(lang, 'itemNoteTitle')} · ${name.main}`} initial={note ?? ''} allowEmpty
              onOk={v => setItemNote(map.id, it.key, v)} onClose={() => setEditNote(false)} />
          </span>
        )}
      </div>
      <div className="qty">{num(it.total)}{sub && <small>{sub}</small>}</div>
      <div className="got">
        {!done && (it.collected > 0 || it.status === 'collecting') && <><Bar value={p} /><small>{num(it.collected)} · {pct(p)}</small></>}
      </div>
      <button className={`donebtn ${done || leaving ? 'on' : ''}`} aria-pressed={done} title={t(lang, 'done')} aria-label={`${t(lang, 'done')}: ${name.main}`}
        onClick={e => { e.stopPropagation(); toggleDone(); }}><UiIcon name="check" size={16} /></button>
      {panel.mounted && <div className={`fold ${panel.closing ? 'closing' : ''}`}><CollectPanel it={it} stack={stack} /></div>}
    </div>
  );
});

/** Big number that counts up or down to its new value. */
function CountUp({ value, fmt = num }: { value: number; fmt?: (v: number) => string }) {
  const full = useStore(s => s.settings.anim) !== 'off';
  const [shown, setShown] = useState(value);
  const prev = useRef(value);
  useEffect(() => {
    if (!full) { setShown(value); prev.current = value; return; }
    const from = prev.current;
    prev.current = value;
    return tweenNumber(from, value, 380, setShown);
  }, [value, full]);
  return <b>{fmt(full ? shown : value)}</b>;
}

/** Expanded panel for a collecting row: progress card (left) + raw materials table (right). */
function CollectPanel({ it, stack }: { it: ProjectItem; stack: number }) {
  const { db, setItemCollected, setItemStatus, toggleItem } = usePick('db', 'setItemCollected', 'setItemStatus', 'toggleItem');
  const lang = useLang();
  const [draft, setDraft] = useState<string | null>(null);
  const p = progress(it);
  const miss = missingQty(it);
  const craftable = isCraftable(db!, it.key);
  const commit = (v: string) => { if (draft === null) return; const n = parseInt(v.replace(/\s/g, ''), 10); if (!Number.isNaN(n)) setItemCollected(it.key, n); setDraft(null); };
  const add = (n: number) => setItemCollected(it.key, Math.max(0, it.collected + n));
  const sh = shulkers(miss, stack);
  return (
    <div className="cpanel" onClick={e => e.stopPropagation()}>
      <div className="ccard prog-card">
        <Glide className="seg" role="group" aria-label={t(lang, 'status')}>
          {STATUSES.map(s => <button key={s} className={it.status === s ? 'on' : ''} aria-pressed={it.status === s} onClick={() => setItemStatus(it.key, s)}>{t(lang, s)}</button>)}
        </Glide>
        <div className="big"><CountUp value={it.collected} /><span>/ {num(it.total)}</span><em>{pct(p)}</em></div>
        <Bar value={p} />
        <div className="ctl">
          <button onClick={() => add(-stack)}>−{stack}</button>
          <input type="text" inputMode="numeric" aria-label={t(lang, 'collected')} autoFocus onFocus={e => e.target.select()} value={draft ?? String(it.collected)}
            onChange={e => setDraft(e.target.value.replace(/[^\d\s]/g, ''))}
            onBlur={e => commit(e.target.value)}
            onKeyDown={e => {
              if (e.key === 'Enter') commit((e.target as HTMLInputElement).value);
              if (e.key === 'Escape') { // focusing the row blurs the field, which keeps what was typed
                e.currentTarget.closest<HTMLElement>('.row')?.focus();
                if (useStore.getState().openItems[it.key]) toggleItem(it.key);
              }
              if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
                e.preventDefault();
                add((e.shiftKey ? stack : 1) * (e.key === 'ArrowUp' ? 1 : -1));
                setDraft(null);
              }
            }} />
          <button onClick={() => add(stack)}>+{stack}</button>
          <button onClick={() => add(27 * stack)}>{t(lang, 'shulkerBtn')}</button>
          {miss > 0 && <button className="fill" onClick={() => setItemCollected(it.key, it.total)}>{t(lang, 'fillAll')} (+{num(miss)})</button>}
        </div>
        <div className="hint">{t(lang, 'stillMissing')} {num(miss)}{sh >= 0.1 ? ` · ≈ ${sh} shulker` : ''}</div>
      </div>
      {craftable && (
        <div className="ccard raw-card">
          <h4><UiIcon name="raw" size={16} />{t(lang, 'rawMaterials')}</h4>
          <RawTable id={it.key} total={it.total} missing={miss} lang={lang} />
        </div>
      )}
    </div>
  );
}

/**
 * Raw materials as an aligned table (F-pattern: names left, numbers right-aligned, tabular).
 * Many base materials wrap into two column groups; intermediate steps listed once underneath.
 */
export function RawTable({ id, total, missing, lang, compact }: { id: string; total: number; missing: number; lang: Lang; compact?: boolean }) {
  const { db } = usePick('db');
  const { need, miss, mids } = useMemo(() => {
    const tree = rawTree(db!, id, total);
    const leafs = new Map<string, number>();
    const mid = new Map<string, number>();
    const walk = (n: RawNode, root: boolean) => {
      if (!n.children.length) { leafs.set(n.id, (leafs.get(n.id) ?? 0) + n.qty); return; }
      if (!root) mid.set(n.id, (mid.get(n.id) ?? 0) + n.qty);
      n.children.forEach(c => walk(c, false));
    };
    walk(tree, true);
    return { need: [...leafs].sort((a, b) => b[1] - a[1]), miss: rawMaterials(db!, id, missing), mids: [...mid] };
  }, [db, id, total, missing]);
  const nm = (k: string) => itemName(db!, k, k, lang).main;
  const wide = !compact && need.length > 4;
  const head = (
    <>
      <span className="rh">{t(lang, 'material')}</span><span className="rh">{t(lang, 'need')}</span><span className="rh">{t(lang, 'stillMissing')}</span>
    </>
  );
  return (
    <>
      <div className={`rawgrid ${wide ? 'wide' : ''}`}>
        {head}{wide && head}
        {need.map(([k, n]) => {
          const m = miss.get(k) ?? 0;
          return (
            <span key={k} style={{ display: 'contents' }}>
              <span className="rn"><Icon id={k} name={nm(k)} /><span title={nm(k)}>{nm(k)}</span></span>
              <span className="rv">{num(n)}</span>
              <span className={`rv ${m ? 'miss' : 'ok'}`}>{m ? num(m) : '✔'}</span>
            </span>
          );
        })}
      </div>
      {mids.length > 0 && (
        <div className="via">{t(lang, 'via')}:
          {mids.slice(0, 6).map(([k, n]) => <span key={k} className="vchip"><Icon id={k} name={nm(k)} />{num(n)} {nm(k)}</span>)}
        </div>
      )}
    </>
  );
}

function HistoryDialog({ project, onClose }: { project: Project; onClose: () => void }) {
  const { settings } = usePick('settings');
  const lang = settings.lang;
  const h = project.history ?? [];
  const W = 560, H = 200, P = 34;
  const xs = (i: number) => P + (h.length > 1 ? (i / (h.length - 1)) * (W - 2 * P) : (W - 2 * P) / 2);
  const ys = (v: number) => H - P - v * (H - 2 * P);
  const pts = h.map((p, i) => `${xs(i)},${ys(p.totalTypes ? p.doneTypes / p.totalTypes : 0)}`).join(' ');
  return (
    <Dialog title={`${t(lang, 'history')} · ${project.name}`} icon="history" onClose={onClose}>
      {!h.length ? <p className="muted">{t(lang, 'historyEmpty')}</p> : (
        <>
          <svg viewBox={`0 0 ${W} ${H}`} className="hist">
            {[0, 0.25, 0.5, 0.75, 1].map(v => (
              <g key={v}><line x1={P} x2={W - P} y1={ys(v)} y2={ys(v)} className="grid" /><text x={2} y={ys(v) + 4}>{v * 100}%</text></g>
            ))}
            <polyline points={pts} className="line" />
            {h.map((p, i) => <circle key={p.date} cx={xs(i)} cy={ys(p.totalTypes ? p.doneTypes / p.totalTypes : 0)} r={4} className="dot"><title>{p.date}</title></circle>)}
          </svg>
          <table className="htable">
            <thead><tr><th>{t(lang, 'date')}</th><th>{t(lang, 'doneTypesCol')}</th><th>%</th><th>{t(lang, 'missingCol')}</th></tr></thead>
            <tbody>
              {[...h].reverse().map(p => (
                <tr key={p.date}><td>{p.date}</td><td className="n">{p.doneTypes} / {p.totalTypes}</td><td className="n">{p.totalTypes ? Math.round((p.doneTypes / p.totalTypes) * 100) : 0}%</td><td className="n">{num(p.missingQty)}</td></tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      <div className="acts"><button className="btn" onClick={onClose}>{t(lang, 'close')}</button></div>
    </Dialog>
  );
}
