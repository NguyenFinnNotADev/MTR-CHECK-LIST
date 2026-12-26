import { useEffect, useState } from 'react';
import { THEMES } from '../core/types';
import type { Lang, Theme } from '../core/types';
import { t } from '../i18n';
import * as io from '../platform';
import { usePick } from '../store';
import { Confirm } from './Dialogs';
import { Glide } from './Glide';
import { UiIcon } from './Icon';
import { revealTheme } from './theme';

const THEME_NAMES: [Theme, string, string][] = [
  ['light', 'Sáng', 'Light'], ['dark', 'Tối', 'Dark'], ['mc-light', 'Minecraft sáng', 'Minecraft light'],
  ['mc-dark', 'Minecraft tối', 'Minecraft dark'], ['glass', 'Liquid Glass', 'Liquid Glass'], ['furina', 'Furina', 'Furina'],
];

export function SettingsTab() {
  const { settings, setSettings, exportAll, importAll, bootAnim, relaunchApp } = usePick('settings', 'setSettings', 'exportAll', 'importAll', 'bootAnim', 'relaunchApp');
  const lang = settings.lang;
  const [pending, setPending] = useState<string | null>(null);
  const [msg, setMsg] = useState<string | null>(null);
  const [meta, setMeta] = useState<{ game?: string; items?: number } | null>(null);
  const [found, setFound] = useState<string[]>([]);
  useEffect(() => { io.readDatabase('meta.json').then(m => setMeta(m as typeof meta)).catch(() => {}); }, []);
  useEffect(() => { io.findLitematicaDirs().then(setFound).catch(() => {}); }, []);

  return (
    <div className="page">
      <div className="settings">
        <div className="card">
          <h2><UiIcon name="language" size={24} />{t(lang, 'language')}</h2>
          <Glide className="seg">
            {([['en', 'English'], ['vi', 'Tiếng Việt'], ['duo', 'Duo (EN + VI)']] as [Lang, string][]).map(([l, n]) => (
              <button key={l} className={lang === l ? 'on' : ''} onClick={() => setSettings({ lang: l })}>{n}</button>
            ))}
          </Glide>
        </div>
        <div className="card">
          <h2><UiIcon name="theme" size={24} />{t(lang, 'theme')}</h2>
          <div className="themes">
            {THEME_NAMES.filter(([id]) => THEMES.includes(id)).map(([id, vi, en]) => (
              <button key={id} className="themecard" aria-pressed={settings.theme === id} onClick={e => revealTheme(e, () => setSettings({ theme: id }))}>
                <span className={`swatch sw-${id}`} aria-hidden><i /><i /><i /></span>{lang === 'en' ? en : vi}
              </button>
            ))}
          </div>
          {settings.theme.startsWith('mc') && (
            <label className="check"><input type="checkbox" className="switch" checked={settings.mcSound} onChange={e => setSettings({ mcSound: e.target.checked })} /> {t(lang, 'mcSound')}</label>
          )}
        </div>
        <div className="card">
          <h2><UiIcon name="pick" size={24} />{t(lang, 'materialsDir')}</h2>
          <div className="pathrow">
            <code className={settings.materialsDir ? '' : 'muted'}>{settings.materialsDir ?? t(lang, 'notSet')}</code>
            <button className="btn" onClick={async () => { const p = await io.pickFolder(settings.materialsDir); if (p) setSettings({ materialsDir: p }); }}><UiIcon name="folder" />{t(lang, 'chooseFolder')}</button>
            {settings.materialsDir && <button className="btn" onClick={() => setSettings({ materialsDir: null })}>{t(lang, 'clear')}</button>}
          </div>
          <p className="muted small">{t(lang, 'materialsDirHint')}</p>
          {found.length > 0 && (
            <div className="found">
              <span className="muted small">{t(lang, 'found')}:</span>
              {found.map(f => (
                <button key={f} className={`btn ${settings.materialsDir === f ? 'on' : ''}`} title={f} onClick={() => setSettings({ materialsDir: f })}>
                  {f.split(/[\\/]/).filter(Boolean).pop()}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="card">
          <h2><UiIcon name="animation" size={24} />{t(lang, 'animations')}</h2>
          <label className="check"><input type="checkbox" className="switch" checked={settings.anim !== 'off'} onChange={e => setSettings({ anim: e.target.checked ? 'full' : 'off' })} /> {t(lang, 'animSwitch')}</label>
          <p className="muted small">{t(lang, settings.anim === 'off' ? 'animOffDesc' : 'animFullDesc')}</p>
          {settings.anim !== bootAnim && (
            <div className="pathrow">
              <button className="btn" onClick={() => void relaunchApp()}><UiIcon name="reset" />{t(lang, 'relaunch')}</button>
              <span className="muted small">{t(lang, settings.anim === 'off' ? 'relaunchOff' : 'relaunchOn')}</span>
            </div>
          )}
        </div>
        <div className="card">
          <h2><UiIcon name="mini" size={24} />{t(lang, 'miniSettings')}</h2>
          <label className="check"><input type="checkbox" className="switch" checked={settings.hideMainOnMini} onChange={e => setSettings({ hideMainOnMini: e.target.checked })} /> {t(lang, 'hideMainOnMini')}</label>
          <label className="check"><input type="checkbox" className="switch" checked={settings.miniOnTop} onChange={e => setSettings({ miniOnTop: e.target.checked })} /> {t(lang, 'onTop')}</label>
          <label className="check">{t(lang, 'opacity')}
            <input type="range" min={0.35} max={1} step={0.05} value={settings.miniOpacity} onChange={e => setSettings({ miniOpacity: Number(e.target.value) })} />
            {Math.round(settings.miniOpacity * 100)}%</label>
        </div>
        <div className="card">
          <h2><UiIcon name="export" size={24} />{t(lang, 'backup')}</h2>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button className="btn" onClick={async () => { if (await io.exportBackup(exportAll())) setMsg('✔'); }}><UiIcon name="export" />{t(lang, 'exportBackup')}</button>
            <button className="btn" onClick={async () => { const s = await io.pickBackup(); if (s) setPending(s); }}><UiIcon name="import" />{t(lang, 'importBackup')}</button>
            {io.isTauri && <button className="btn" onClick={() => io.openDataFolder()}><UiIcon name="folder" />{t(lang, 'openFolder')}</button>}
            {msg && <span className="muted" style={{ alignSelf: 'center' }}>{msg}</span>}
          </div>
        </div>
        {meta && <p className="muted">{t(lang, 'dataInfo')}: {meta.game?.split('\n')[0]} · {meta.items} items</p>}
      </div>
      {pending && (
        <Confirm lang={lang} text={t(lang, 'importBackupQ')} yes={t(lang, 'importBackup')}
          onYes={() => { try { importAll(pending); setMsg('✔'); } catch (e) { setMsg(String(e)); } }}
          onClose={() => setPending(null)} />
      )}
    </div>
  );
}
