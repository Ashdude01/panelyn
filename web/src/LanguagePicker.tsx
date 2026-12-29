// One icon opens a searchable list; on a phone it is a drawer from the bottom.
import { useState } from 'react';
import { createPortal } from 'react-dom';
import { Icon } from './icons';
import { LANGUAGES, useT } from './i18n';

export function LanguagePicker() {
  const { t } = useT();
  const [open, setOpen] = useState(false);
  return (
    <>
      <button className="iconbtn" aria-label={t('ui.settings.language')} title={t('ui.settings.language')} aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(true)}>
        <Icon name="globe" />
      </button>
      {open && createPortal(<Chooser close={() => setOpen(false)} />, document.body)}
    </>
  );
}

function Chooser({ close }: { close: () => void }) {
  const { lang, setLang, t } = useT();
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(() => LANGUAGES.findIndex((l) => l.code === lang));
  const wanted = query.trim().toLowerCase();
  const list = LANGUAGES.filter((l) => `${l.name} ${l.english} ${l.code}`.toLowerCase().includes(wanted));
  const pick = (i: number) => {
    const item = list[i];
    if (item) { setLang(item.code); close(); }
  };
  const move = (to: number) => {
    const next = Math.max(0, Math.min(to, list.length - 1));
    setIndex(next);
    document.getElementById(`lang-${list[next]?.code}`)?.scrollIntoView({ block: 'nearest' });
  };
  // Phones would pop up the keyboard over the list, so only larger screens focus the search box.
  const focus = window.matchMedia('(min-width: 721px)').matches;
  return (
    <div className="sheet-back" onClick={close}>
      <div className="sheet" role="dialog" aria-modal="true" aria-label={t('ui.settings.language')} onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === 'Escape') close();
          if (e.key === 'ArrowDown') { e.preventDefault(); move(index + 1); }
          if (e.key === 'ArrowUp') { e.preventDefault(); move(index - 1); }
          if (e.key === 'Enter') { e.preventDefault(); pick(index); }
        }}>
        <span className="grip" aria-hidden="true" />
        <div className="sheet-head">
          <h3>{t('ui.settings.language')}</h3>
          <button className="link" onClick={close}>{t('ui.close')}</button>
        </div>
        <div className="sheet-search">
          <Icon name="search" />
          <input autoFocus={focus} value={query} placeholder={t('ui.search.short')} aria-label={t('ui.search.short')}
            onChange={(e) => { setQuery(e.target.value); setIndex(0); }} />
        </div>
        <ul role="listbox" aria-label={t('ui.settings.language')}>
          {list.map((l, i) => (
            <li key={l.code}>
              <button id={`lang-${l.code}`} role="option" aria-selected={l.code === lang} className={i === index ? 'active' : ''} onMouseEnter={() => setIndex(i)} onClick={() => pick(i)}>
                <span className="code">{l.code.toUpperCase()}</span>
                <span className="names"><b lang={l.code}><bdi>{l.name}</bdi></b><small dir="ltr">{l.english}</small></span>
                {l.code === lang && <Icon name="check" />}
              </button>
            </li>
          ))}
          {!list.length && <li className="muted pad">{t('ui.search.empty')}</li>}
        </ul>
      </div>
    </div>
  );
}
