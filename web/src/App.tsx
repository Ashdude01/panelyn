import { useCallback, useEffect, useState, type ComponentType } from 'react';
import { api, DEMO, type Site } from './api';
import { Icon, Logo, type IconName } from './icons';
import { LanguagePicker } from './LanguagePicker';
import { useT, type Key } from './i18n';
import { Apps } from './pages/Apps';
import { Backups } from './pages/Backups';
import { Home } from './pages/Home';
import { Login } from './pages/Login';
import { Databases, Security, Settings, Soon } from './pages/Other';
import { NewSite, SiteDetail, Sites } from './pages/Sites';
import { Cron, Domains, Files, Git, Logs, Ssl } from './pages/Tools';
import { store, ThemePicker } from './theme';
import { Empty, ToastContext } from './ui';

const SITE_PAGES = { files: Files, domains: Domains, ssl: Ssl, git: Git, apps: Apps, cron: Cron, logs: Logs } satisfies
  Record<string, ComponentType<{ site: Site; changed: (site: Site) => void }>>;
const SOON = { email: 'mail', dns: 'server' } as const;

type SitePage = keyof typeof SITE_PAGES;
type SoonPage = keyof typeof SOON;
export type Page = 'home' | 'sites' | 'new' | 'site' | 'databases' | 'backups' | 'security' | 'settings' | SitePage | SoonPage;
export type Go = (page: Page, domain?: string) => void;

type Item = { page: Page; icon: IconName };
const NAV: { group: Key; items: Item[] }[] = [
  { group: 'ui.group.hosting', items: [
    { page: 'home', icon: 'home' }, { page: 'sites', icon: 'globe' }, { page: 'domains', icon: 'link' },
    { page: 'ssl', icon: 'shield' }, { page: 'files', icon: 'folder' }, { page: 'databases', icon: 'database' },
  ] },
  { group: 'ui.group.deploy', items: [
    { page: 'git', icon: 'branch' }, { page: 'apps', icon: 'box' }, { page: 'cron', icon: 'clock' }, { page: 'logs', icon: 'list' },
  ] },
  { group: 'ui.group.server', items: [
    { page: 'email', icon: 'mail' }, { page: 'dns', icon: 'server' }, { page: 'backups', icon: 'archive' },
    { page: 'security', icon: 'lock' }, { page: 'settings', icon: 'settings' },
  ] },
];
const ITEMS = NAV.flatMap((g) => g.items);
const label = (page: Page) => `ui.nav.${page}` as Key;

export function ThemeButton() {
  const { t } = useT();
  const [open, setOpen] = useState(false);
  return (
    <div className="pop">
      <button className="iconbtn" aria-label={t('ui.theme.title')} title={t('ui.theme.title')} aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="palette" />
      </button>
      {open && (<><div className="scrim" onClick={() => setOpen(false)} /><div className="popover"><ThemePicker /></div></>)}
    </div>
  );
}

function Search({ sites, go, close }: { sites: Site[]; go: Go; close: () => void }) {
  const { t } = useT();
  const [query, setQuery] = useState('');
  const [index, setIndex] = useState(0);
  const items: { label: string; icon: IconName; run: () => void }[] = [
    { label: t('ui.sites.new'), icon: 'plus' as const, run: () => go('new') },
    ...ITEMS.map((n) => ({ label: t(label(n.page)), icon: n.icon, run: () => go(n.page) })),
    ...sites.map((s) => ({ label: s.domain, icon: 'globe' as const, run: () => go('site', s.domain) })),
  ].filter((i) => i.label.toLowerCase().includes(query.trim().toLowerCase()));
  const pick = (i: number) => {
    const item = items[i];
    if (item) { item.run(); close(); }
  };
  return (
    <div className="overlay" onClick={close}>
      <div className="palette" role="dialog" aria-label={t('ui.search.open')} onClick={(e) => e.stopPropagation()}>
        <div className="palette-input">
          <Icon name="search" />
          <input autoFocus value={query} placeholder={t('ui.search.placeholder')}
            onChange={(e) => { setQuery(e.target.value); setIndex(0); }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') { e.preventDefault(); setIndex(Math.min(index + 1, items.length - 1)); }
              if (e.key === 'ArrowUp') { e.preventDefault(); setIndex(Math.max(index - 1, 0)); }
              if (e.key === 'Enter') pick(index);
            }} />
          <kbd>Esc</kbd>
        </div>
        <ul>
          {items.map((item, i) => (
            <li key={item.label}>
              <button className={i === index ? 'active' : ''} onMouseEnter={() => setIndex(i)} onClick={() => pick(i)}><Icon name={item.icon} />{item.label}</button>
            </li>
          ))}
          {!items.length && <li className="muted pad">{t('ui.search.empty')}</li>}
        </ul>
      </div>
    </div>
  );
}

export function App() {
  const { t } = useT();
  const [user, setUser] = useState<string | null>(null);
  const [page, setPage] = useState<Page>('home');
  const [domain, setDomain] = useState('');
  const [draft, setDraft] = useState('');
  const [sites, setSites] = useState<Site[]>([]);
  const [searching, setSearching] = useState(false);
  const [collapsed, setCollapsed] = useState(() => store.get('sidebar') === 'collapsed');
  const [drawer, setDrawer] = useState(false);
  const [toast, setToast] = useState<{ message: string; bad: boolean; id: number } | null>(null);
  const notify = useCallback((message: string, bad = false) => setToast({ message, bad, id: Date.now() }), []);
  const go: Go = (next, d) => {
    if (d) setDomain(d);
    if (next !== 'new') setDraft('');
    setDrawer(false);
    setPage(next);
    window.scrollTo(0, 0);
  };
  const changed = (site: Site) => setSites((all) => all.map((s) => (s.domain === site.domain ? site : s)));

  // A session cookie from earlier keeps the administrator signed in.
  useEffect(() => { api.me().then((me) => setUser(me.name), () => {}); }, []);
  useEffect(() => { if (user) api.sites().then(setSites, () => setUser(null)); }, [user, page]);

  const toggle = () => { store.set('sidebar', collapsed ? 'open' : 'collapsed'); setCollapsed(!collapsed); };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); setSearching(true); }
      if (e.key === 'Escape') { setSearching(false); setDrawer(false); }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 3500);
    return () => clearTimeout(timer);
  }, [toast]);

  const toastView = toast && (
    <div className={toast.bad ? 'toast bad' : 'toast'} role="status" key={toast.id}><Icon name={toast.bad ? 'alert' : 'check'} />{toast.message}</div>
  );
  if (!user) return <ToastContext.Provider value={notify}><Login done={setUser} />{toastView}</ToastContext.Provider>;

  const site = sites.find((s) => s.domain === domain) ?? sites[0];
  const active = page === 'new' || page === 'site' ? 'sites' : page;
  const sitePage = page in SITE_PAGES ? (page as SitePage) : null;
  const SiteView = sitePage ? SITE_PAGES[sitePage] : null;

  return (
    <ToastContext.Provider value={notify}>
      <div className={collapsed ? 'shell collapsed' : 'shell'}>
        <button className="menubtn" aria-label={t('ui.menu.open')} aria-expanded={drawer} onClick={() => setDrawer(true)}><Icon name="menu" /></button>
        {drawer && <div className="drawer-scrim" onClick={() => setDrawer(false)} />}
        <aside className={drawer ? 'sidebar open' : 'sidebar'}>
          <div className="brand"><Logo /><span>{__PRODUCT_NAME__}</span>
            <button className="collapse" aria-label={t(collapsed ? 'ui.menu.expand' : 'ui.menu.collapse')} title={t(collapsed ? 'ui.menu.expand' : 'ui.menu.collapse')} aria-pressed={collapsed} onClick={toggle}>
              <Icon name="chevron" />
            </button>
          </div>
          <button className="side-search" title={t('ui.search.open')} onClick={() => setSearching(true)}>
            <Icon name="search" /><span>{t('ui.search.short')}</span><kbd>Ctrl K</kbd>
          </button>
          <button className="side-new" title={t('ui.sites.new')} onClick={() => go('new')}><Icon name="plus" /><span>{t('ui.sites.new')}</span></button>
          <nav aria-label={__PRODUCT_NAME__}>
            {NAV.map((g) => (
              <div className="navgroup" key={g.group}>
                <p>{t(g.group)}</p>
                {g.items.map((n) => (
                  <button key={n.page} className="navitem" title={t(label(n.page))} aria-current={active === n.page ? 'page' : undefined} onClick={() => go(n.page)}>
                    <Icon name={n.icon} /><span>{t(label(n.page))}</span>
                    {n.page in SOON && <em>{t('ui.soon')}</em>}
                  </button>
                ))}
              </div>
            ))}
            <div className="side-tools"><LanguagePicker /><ThemeButton /></div>
          </nav>
          <div className="side-foot">
            <div className="usercard">
              <span className="userbadge">{user[0]?.toUpperCase()}</span>
              <span className="who"><b dir="ltr">{user}</b><small>{t('ui.role.admin')}</small></span>
              <button className="signout" aria-label={t('ui.logout')} title={t('ui.logout')} onClick={() => void api.logout().finally(() => { setUser(null); setPage('home'); })}>
                <Icon name="logout" />
              </button>
            </div>
          </div>
        </aside>
        <div className="content">
          <main key={page + domain}>
            {page === 'home' && <Home sites={sites} go={go} start={(value) => { setDraft(value); go('new'); }} />}
            {page === 'sites' && <Sites sites={sites} go={go} />}
            {page === 'new' && <NewSite initial={draft} go={go} created={(s) => setSites((all) => [...all, s])} />}
            {page === 'site' && site && <SiteDetail site={site} go={go} changed={changed} removed={(d) => setSites((all) => all.filter((s) => s.domain !== d))} />}
            {sitePage && SiteView && (
              <>
                <div className="pagehead">
                  <h1>{t(label(sitePage))}</h1>
                  {site && (
                    <select aria-label={t('ui.nav.sites')} dir="ltr" value={site.domain} onChange={(e) => setDomain(e.target.value)}>
                      {sites.map((s) => <option key={s.domain}>{s.domain}</option>)}
                    </select>
                  )}
                </div>
                {site ? <SiteView key={site.domain} site={site} changed={changed} />
                  : <section className="card"><Empty icon="globe">{t('ui.sites.empty')}</Empty></section>}
              </>
            )}
            {page === 'databases' && <Databases />}
            {page === 'backups' && <Backups sites={sites} />}
            {page === 'security' && <Security />}
            {page === 'settings' && <Settings />}
            {page in SOON && <Soon icon={SOON[page as SoonPage]} title={label(page)} body={`ui.soon.${page}` as Key} />}
          </main>
          {DEMO && <p className="demo">{t('ui.demo.banner')}</p>}
        </div>
        {searching && <Search sites={sites} go={go} close={() => setSearching(false)} />}
        {toastView}
      </div>
    </ToastContext.Provider>
  );
}
