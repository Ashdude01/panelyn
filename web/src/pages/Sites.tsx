import { useState, type FormEvent } from 'react';
import { api, type Site } from '../api';
import type { Go, Page } from '../App';
import { Icon, type IconName } from '../icons';
import { useT, type Key } from '../i18n';
import { Confirm, daysLeft, Empty, useAction } from '../ui';
import { SSL_WARNING_DAYS } from './Home';

export function SslBadge({ site }: { site: Site }) {
  const { t } = useT();
  if (!site.tls) return <span className="badge"><Icon name="alert" />{t('ui.ssl.none')}</span>;
  const days = daysLeft(site.cert_expires);
  const low = days <= SSL_WARNING_DAYS;
  return <span className={low ? 'badge warn' : 'badge ok'}><Icon name={low ? 'alert' : 'shield'} />{t('ui.ssl.days', { days })}</span>;
}

export function Sites({ sites, go }: { sites: Site[]; go: Go }) {
  const { t } = useT();
  return (
    <>
      <div className="pagehead"><h1>{t('ui.nav.sites')}</h1>
        <button className="btn primary" onClick={() => go('new')}><Icon name="plus" />{t('ui.sites.new')}</button></div>
      <section className="card">
        {!sites.length && <Empty icon="globe">{t('ui.sites.empty')}</Empty>}
        {sites.map((s) => (
          <button className="siterow" key={s.domain} onClick={() => go('site', s.domain)}>
            <span className="avatar">{s.domain[0]?.toUpperCase()}</span>
            <span className="grow"><b dir="ltr">{s.domain}</b><small dir="ltr">{s.aliases.join(', ') || 'PHP 8.3'}</small></span>
            {!s.enabled && <span className="badge warn">{t('ui.site.suspended')}</span>}
            <SslBadge site={s} />
            <Icon name="arrow" />
          </button>
        ))}
      </section>
    </>
  );
}

export function NewSite({ initial, created, go }: { initial: string; created: (site: Site) => void; go: Go }) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [value, setValue] = useState(initial);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      const site = await api.createSite(value.trim().toLowerCase());
      created(site);
      go('site', site.domain);
    }, 'ui.create.done');
  };
  return (
    <div className="narrow">
      <h1>{t('ui.sites.new')}</h1>
      <p className="muted">{t('ui.home.new_hint')}</p>
      <form className="card" onSubmit={submit}>
        <label>{t('ui.new.domain')}
          <input className="big" required autoFocus dir="ltr" placeholder="meri-dukan.in" value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
        <p className="note"><Icon name="shield" />{t('ui.new.defaults')}</p>
        <button className="btn primary wide" disabled={busy}>{busy ? <><span className="spinner" />{t('ui.create.working')}</> : <>{t('ui.new.create')}<Icon name="arrow" /></>}</button>
      </form>
    </div>
  );
}

const TOOLS: { page: Page; icon: IconName; label: Key; hint: Key }[] = [
  { page: 'files', icon: 'folder', label: 'ui.nav.files', hint: 'ui.tool.files' },
  { page: 'domains', icon: 'link', label: 'ui.nav.domains', hint: 'ui.tool.domains' },
  { page: 'ssl', icon: 'shield', label: 'ui.nav.ssl', hint: 'ui.tool.ssl' },
  { page: 'git', icon: 'branch', label: 'ui.nav.git', hint: 'ui.tool.git' },
  { page: 'apps', icon: 'box', label: 'ui.nav.apps', hint: 'ui.tool.apps' },
  { page: 'cron', icon: 'clock', label: 'ui.nav.cron', hint: 'ui.tool.cron' },
  { page: 'logs', icon: 'list', label: 'ui.nav.logs', hint: 'ui.tool.logs' },
];

export function SiteDetail({ site, changed, removed, go }: { site: Site; changed: (site: Site) => void; removed: (domain: string) => void; go: Go }) {
  const { t } = useT();
  const { busy, run } = useAction();
  return (
    <>
      <div className="pagehead">
        <div className="title"><span className="avatar big">{site.domain[0]?.toUpperCase()}</span><h1 dir="ltr">{site.domain}</h1></div>
        <span className={site.enabled ? 'badge ok' : 'badge warn'}>{t(site.enabled ? 'ui.site.live' : 'ui.site.suspended')}</span>
      </div>
      <div className="grid three">
        {TOOLS.map((tool) => (
          <button className="card tool" key={tool.page} onClick={() => go(tool.page, site.domain)}>
            <span className="chip"><Icon name={tool.icon} /></span>
            <b>{t(tool.label)}</b>
            <small>{t(tool.hint)}</small>
          </button>
        ))}
      </div>
      <section className="card">
        <div className="line"><span>{t('ui.site.isolation')}</span><span className="badge ok">{t('ui.site.isolated')}</span></div>
        <div className="line"><span>{t(site.enabled ? 'ui.site.suspend_hint' : 'ui.site.resume_hint')}</span>
          <button className="btn" disabled={busy} onClick={() => void run(async () => changed(await api.setEnabled(site.domain, !site.enabled)), 'ui.saved')}>
            {t(site.enabled ? 'ui.site.suspend' : 'ui.site.resume')}
          </button></div>
        <div className="line"><span>{t('ui.site.delete_hint')}</span>
          <Confirm label={t('ui.site.delete')} disabled={busy} onConfirm={() => void run(async () => {
            await api.deleteSite(site.domain);
            removed(site.domain);
            go('sites');
          }, 'ui.site.deleted')} /></div>
      </section>
    </>
  );
}
