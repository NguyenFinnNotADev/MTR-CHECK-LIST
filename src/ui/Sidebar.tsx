import { FURINA } from '../core/types';
import { pct } from '../core/format';
import { projectQty } from '../core/view';
import { t } from '../i18n';
import { usePick, type Tab } from '../store';
import { Glide } from './Glide';
import { Bar } from './Bar';
import { UiIcon, type UiIconName } from './Icon';

export function Sidebar({ onPick }: { onPick: () => void }) {
  const { maps, projects, settings, tab, setTab, selectProject } = usePick('maps', 'projects', 'settings', 'tab', 'setTab', 'selectProject');
  const lang = settings.lang;
  const tabs: [Tab, Parameters<typeof t>[1], UiIconName][] = [
    ['materials', 'tabMaterials', 'materials'], ['plan', 'tabPlan', 'plan'], ['maps', 'tabMaps', 'maps'], ['settings', 'tabSettings', 'settings'],
  ];
  return (
    <aside className="side">
      <div className="brand">
        <img src="/logo.png" alt="" draggable={false} />
        <div>MTR Check list<small>{FURINA ? 'Furina Edition' : t(lang, 'appSub')}</small></div>
      </div>
      <Glide nav className="tabs">
        {tabs.map(([id, k, ic]) => (
          <button key={id} className={`tab ${tab === id ? 'on' : ''}`} aria-current={tab === id ? 'page' : undefined} onClick={() => setTab(id)}><UiIcon name={ic} />{t(lang, k)}</button>
        ))}
      </Glide>
      <h2>{t(lang, 'builds')}</h2>
      <button className="btn" onClick={onPick}><UiIcon name="pick" />{t(lang, 'pickFile')}</button>
      {maps.map(m => {
        const ps = Object.values(projects).filter(p => p.mapId === m.id).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
        if (!ps.length) return null;
        return (
          <div key={m.id} style={{ display: 'contents' }}>
            <div className="lbl">{m.name}</div>
            {ps.map(p => {
              const { ratio } = projectQty(p);
              return (
                <button key={p.id} className={`proj ${p.id === settings.currentProject && tab === 'materials' ? 'on' : ''}`} onClick={() => selectProject(p.id)} title={p.name}>
                  <b><span className="marquee">{p.name}</span></b>
                  <span>{p.items.length} {t(lang, 'types')} · {pct(ratio)}</span>
                  <Bar className="bar" value={ratio} />
                </button>
              );
            })}
          </div>
        );
      })}
    </aside>
  );
}
