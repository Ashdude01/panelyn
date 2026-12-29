// Run a container image as the site.
import { useState, type FormEvent } from 'react';
import { api, type EnvVar, type Site } from '../api';
import { Icon } from '../icons';
import { useT } from '../i18n';
import { Confirm, Loading, useAction, useLoad } from '../ui';

const EXAMPLES: [string, number][] = [['nginx:alpine', 80], ['httpd:alpine', 80], ['ghost:alpine', 2368]];

/** One `NAME=value` per line. */
function parseEnv(text: string): EnvVar[] {
  return text.split('\n').map((line) => line.trim()).filter(Boolean).map((line) => {
    const at = line.indexOf('=');
    return at < 0 ? { name: line, value: '' } : { name: line.slice(0, at), value: line.slice(at + 1) };
  });
}

export function Apps({ site, changed }: { site: Site; changed: (site: Site) => void }) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [image, setImage] = useState(site.app_image);
  const [port, setPort] = useState(String(site.app_port || 80));
  const [env, setEnv] = useState('');
  const [data, setData] = useState(site.app_data);
  const [logs, setLogs] = useState<string | null>(null);
  const state = useLoad(() => api.app(site.domain), [site.domain, site.app_image]);
  const deploy = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => { changed(await api.deployApp(site.domain, image.trim(), Number(port), parseEnv(env), data.trim())); state.reload(); }, 'ui.apps.done');
  };
  const [installed, setInstalled] = useState<string | null>(null);
  return (
    <>
      <section className="card">
        <div className="cardhead"><h3>WordPress</h3>
          <button className="btn primary" disabled={busy || !!site.app_image} onClick={() => void run(async () => setInstalled((await api.wordpress(site.domain)).database), 'ui.wp.done')}>
            {busy && <span className="spinner" />}{t('ui.wp.install')}
          </button></div>
        <p className="muted">{t('ui.wp.help')}</p>
        {installed && <p><a href={`http://${site.domain}/wp-admin/install.php`} target="_blank" rel="noreferrer">{t('ui.wp.finish')}</a> · <code dir="ltr">{installed}</code></p>}
      </section>
      {!state.data ? <Loading error={state.error} /> : state.data.image && (
        <section className="card">
          <div className="line">
            <span><code dir="ltr">{state.data.image}</code></span>
            <span className={state.data.running ? 'badge ok' : 'badge warn'}>{t(state.data.running ? 'ui.service.on' : 'ui.service.off')}</span>
          </div>
          <div className="actions">
            <button className="btn" disabled={busy} onClick={() => void run(async () => setLogs((await api.appLogs(site.domain)).text))}><Icon name="list" />{t('ui.nav.logs')}</button>
            <Confirm label={t('ui.apps.remove')} disabled={busy} onConfirm={() => void run(async () => { changed(await api.removeApp(site.domain)); setLogs(null); state.reload(); }, 'ui.deleted')} />
          </div>
          {logs !== null && <pre className="log" dir="ltr">{logs || '—'}</pre>}
        </section>
      )}
      <form className="card" onSubmit={deploy}>
        <label>{t('ui.apps.image')}<input required dir="ltr" placeholder="nginx:alpine" value={image} onChange={(e) => setImage(e.target.value)} /></label>
        <div className="actions">
          {EXAMPLES.map(([name, number]) => (
            <button type="button" className="badge" dir="ltr" key={name} onClick={() => { setImage(name); setPort(String(number)); }}>{name}</button>
          ))}
        </div>
        <label>{t('ui.apps.port')}<input required dir="ltr" type="number" min={1} max={65535} value={port} onChange={(e) => setPort(e.target.value)} /></label>
        <label>{t('ui.apps.env')}<textarea dir="ltr" rows={3} placeholder="NAME=value" value={env} onChange={(e) => setEnv(e.target.value)} /></label>
        <label>{t('ui.apps.data')}<input dir="ltr" placeholder="/var/lib/app" value={data} onChange={(e) => setData(e.target.value)} /></label>
        <p className="note"><Icon name="alert" />{t('ui.apps.note')}</p>
        <button className="btn primary" disabled={busy}>{busy && <span className="spinner" />}{t('ui.apps.deploy')}</button>
      </form>
    </>
  );
}
