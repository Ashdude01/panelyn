import { useState } from 'react';
import { api, type AuditEvent, type Site } from '../api';
import type { Go } from '../App';
import { Icon, type IconName } from '../icons';
import { useT, type Key } from '../i18n';
import { daysLeft, Loading, useLoad, useText, useWhen } from '../ui';

export const SSL_WARNING_DAYS = 14;

function Stat({ icon, label, value, note, warn, onClick }: { icon: IconName; label: string; value: string; note: string; warn?: boolean; onClick: () => void }) {
  return (
    <button className="card statcard" onClick={onClick}>
      <span className={warn ? 'chip warn' : 'chip'}><Icon name={icon} /></span>
      <span className="statlabel">{label}</span>
      <b className="stat">{value}</b>
      <small>{note}</small>
    </button>
  );
}

export function Events({ events }: { events: AuditEvent[] }) {
  const text = useText();
  const when = useWhen();
  if (!events.length) return <p className="muted">—</p>;
  return (
    <>
      {events.map((e, i) => (
        <div className="event" key={`${e.time}-${i}`}>
          <span className={e.outcome === 'ok' ? 'chip' : 'chip warn'}><Icon name={e.outcome === 'ok' ? 'check' : 'alert'} /></span>
          <span className="grow">{text(`ui.action.${e.action}`)}{e.target !== '-' && <bdi className="muted"> · {e.target}</bdi>}<small>{e.user} · {when(e.time)}</small></span>
        </div>
      ))}
    </>
  );
}

export function Home({ sites, go, start }: { sites: Site[]; go: Go; start: (domain: string) => void }) {
  const { t } = useT();
  const [domain, setDomain] = useState('');
  const overview = useLoad(api.overview, []);
  const hour = new Date().getHours();
  const greeting: Key = hour < 12 ? 'ui.home.morning' : hour < 17 ? 'ui.home.afternoon' : 'ui.home.evening';
  const expiring = sites.filter((s) => s.tls && daysLeft(s.cert_expires) <= SSL_WARNING_DAYS);
  const secured = sites.filter((s) => s.tls).length;
  const usage = overview.data && [
    ['ui.server.cpu', overview.data.stats.load_percent],
    ['ui.server.ram', overview.data.stats.memory_percent],
    ['ui.server.disk', overview.data.stats.disk_percent],
  ] as const;
  return (
    <>
      <div className="hello">
        <h1>{t(greeting)}</h1>
        <p>{expiring.length ? t('ui.home.attention', { count: expiring.length }) : t('ui.home.all_good')}</p>
      </div>
      <form className="starter" onSubmit={(e) => { e.preventDefault(); start(domain); }}>
        <label htmlFor="starter">{t('ui.home.start_title')}</label>
        <div>
          <input id="starter" required value={domain} dir="ltr" placeholder="meri-dukan.in" onChange={(e) => setDomain(e.target.value)} />
          <button className="btn primary">{t('ui.new.create')}<Icon name="arrow" /></button>
        </div>
        <small>{t('ui.new.defaults')}</small>
      </form>
      {expiring.map((s) => (
        <div className="alert" key={s.domain}>
          <span className="chip warn"><Icon name="alert" /></span>
          <span className="grow">{t('ui.home.ssl_expiring', { domain: s.domain, days: daysLeft(s.cert_expires) })}</span>
          <button className="btn" onClick={() => go('ssl', s.domain)}>{t('ui.home.fix')}</button>
        </div>
      ))}
      <div className="grid three">
        <Stat icon="globe" label={t('ui.nav.sites')} value={String(sites.length)} note={t('ui.home.live_count', { count: sites.filter((s) => s.enabled).length })} onClick={() => go('sites')} />
        <Stat icon="shield" label={t('ui.home.https')} value={`${secured}/${sites.length}`} warn={secured < sites.length} note={t('ui.home.https_note')} onClick={() => go('ssl')} />
        <Stat icon="bolt" label={t('ui.home.services')} value={overview.data ? `${overview.data.services.filter((s) => s.active).length}/${overview.data.services.length}` : '…'}
          warn={overview.data?.services.some((s) => !s.active)} note={overview.data?.services.map((s) => s.name).join(' · ') ?? ''} onClick={() => go('security')} />
      </div>
      {!overview.data ? <Loading error={overview.error} /> : (
        <div className="grid split">
          <section className="card">
            <div className="cardhead"><h3>{t('ui.activity.title')}</h3></div>
            <Events events={overview.data.events.slice(0, 6)} />
          </section>
          <section className="card">
            <div className="cardhead"><h3>{t('ui.server.title')}</h3></div>
            {usage?.map(([label, value]) => (
              <div className="usage" key={label}>
                <span>{t(label)}</span><b>{value}%</b>
                <div className="meter"><i style={{ width: `${value}%` }} /></div>
              </div>
            ))}
          </section>
        </div>
      )}
    </>
  );
}
