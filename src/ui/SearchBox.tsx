import type { Lang } from '../core/types';
import { t } from '../i18n';
import { UiIcon } from './Icon';

export function SearchBox({ lang, value, onChange, placeholder }: { lang: Lang; value: string; onChange: (v: string) => void; placeholder: string }) {
  return (
    <label className="searchbox"><UiIcon name="search" size={16} />
      <input placeholder={placeholder} aria-label={placeholder} value={value} onChange={e => onChange(e.target.value)}
        onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); onChange(''); } }} />
      {value && <button title={t(lang, 'clearSearch')} aria-label={t(lang, 'clearSearch')} onClick={() => onChange('')}><UiIcon name="close" size={14} /></button>}
    </label>
  );
}
