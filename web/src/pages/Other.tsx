// Server-wide pages, and honest placeholders for what is not built yet.
import { useState, type FormEvent } from 'react';
import { api, type NewDatabase } from '../api';
import { LanguagePicker } from '../LanguagePicker';
import { Icon, type IconName } from '../icons';
import { useT, type Key } from '../i18n';
import { ThemePicker } from '../theme';
import { Confirm, Empty, Loading, useAction, useLoad, useWhen } from '../ui';
import { Events } from './Home';

export function Databases() {
  const { t } = useT();
  const { busy, run } = useAction();
  const when = useWhen();
  const [name, setName] = useState('');
  const [made, setMade] = useState<NewDatabase | null>(null);
  const list = useLoad(api.databases, []);
  const create = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => { setMade(await api.createDatabase(name.trim())); setName(''); list.reload(); }, 'ui.db.created');
  };
  return (
    <>
      <h1>{t('ui.nav.databases')}</h1>
      {made && (
        <section className="card once" role="status">
          <h3>{t('ui.db.once')}</h3>
          <dl dir="ltr"><dt>database</dt><dd>{made.database}</dd><dt>user</dt><dd>{made.user}</dd><dt>password</dt><dd>{made.password}</dd></dl>
          <button className="btn" onClick={() => setMade(null)}>{t('ui.close')}</button>
        </section>
      )}
      <section className="card">
        <form className="inline" onSubmit={create}>
          <input required dir="ltr" pattern="[a-z][a-z0-9_]{0,31}" title={t('ui.db.name_hint')} placeholder="shop" aria-label={t('ui.db.name')} value={name} onChange={(e) => setName(e.target.value)} />
          <button className="btn primary" disabled={busy}><Icon name="plus" />{t('ui.db.create')}</button>
        </form>
        <p className="muted small">{t('ui.db.name_hint')}</p>
        {!list.data ? <Loading error={list.error} /> : (
          <>
            {!list.data.length && <Empty icon="database">{t('ui.db.empty')}</Empty>}
            {list.data.map((d) => (
              <div className="row" key={d.name}><span className="rowmain"><Icon name="database" /><bdi>pl_{d.name}</bdi></span><small className="muted">{when(d.created)}</small>
                <Confirm label={t('ui.delete')} disabled={busy} onConfirm={() => void run(async () => { await api.deleteDatabase(d.name); list.reload(); }, 'ui.deleted')} /></div>
            ))}
          </>
        )}
      </section>
    </>
  );
}

export function Security() {
  const { t } = useT();
  const overview = useLoad(api.overview, []);
  return (
    <>
      <h1>{t('ui.nav.security')}</h1>
      {!overview.data ? <Loading error={overview.error} /> : (
        <>
          <section className="card">
            {overview.data.services.map((s) => (
              <div className="line" key={s.name}><span dir="ltr">{s.name}</span><span className={s.active ? 'badge ok' : 'badge warn'}>{t(s.active ? 'ui.service.on' : 'ui.service.off')}</span></div>
            ))}
            <div className="line"><span>{t('ui.settings.twofa')}</span><span className="badge ok">{t('ui.settings.required')}</span></div>
          </section>
          <section className="card"><div className="cardhead"><h3>{t('ui.security.audit')}</h3></div><Events events={overview.data.events} /></section>
        </>
      )}
    </>
  );
}

export function Settings() {
  const { t } = useT();
  return (
    <div className="narrow">
      <h1>{t('ui.nav.settings')}</h1>
      <section className="card"><div className="cardhead"><h3>{t('ui.theme.title')}</h3></div><ThemePicker /></section>
      <section className="card">
        <div className="line"><span>{t('ui.settings.language')}</span><LanguagePicker /></div>
        <div className="line"><span>{t('ui.settings.whatsapp')}</span><span className="badge">{t('ui.soon')}</span></div>
      </section>
    </div>
  );
}

export function Soon({ icon, title, body }: { icon: IconName; title: Key; body: Key }) {
  const { t } = useT();
  return (
    <>
      <h1>{t(title)}</h1>
      <section className="card center"><Empty icon={icon}>{t(body)}</Empty><span className="badge">{t('ui.soon')}</span></section>
    </>
  );
}
