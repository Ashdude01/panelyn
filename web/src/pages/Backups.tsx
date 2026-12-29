// Backups of one site or one database, with a daily schedule.
import { useState } from 'react';
import { api, DEMO, downloadUrl, type BackupKind, type Site } from '../api';
import { Icon } from '../icons';
import { useT } from '../i18n';
import { Confirm, Empty, Loading, useAction, useLoad, useWhen } from '../ui';

const size = (bytes: number) => (bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`);

function Copies({ kind, name }: { kind: BackupKind; name: string }) {
  const { t } = useT();
  const when = useWhen();
  const { busy, run } = useAction();
  const list = useLoad(() => api.backups(kind, name), [kind, name]);
  if (!list.data) return <Loading error={list.error} />;
  const act = (work: () => Promise<unknown>, done: 'ui.backup.made' | 'ui.backup.restored' | 'ui.deleted' | 'ui.saved') =>
    void run(async () => { await work(); list.reload(); }, done);
  return (
    <section className="card">
      <div className="cardhead">
        <label className="tick">
          <input type="checkbox" checked={list.data.daily} disabled={busy} onChange={(e) => act(() => api.dailyBackup(kind, name, e.target.checked), 'ui.saved')} />
          <span>{t('ui.backup.daily')}</span>
        </label>
        <button className="btn primary" disabled={busy} onClick={() => act(() => api.createBackup(kind, name), 'ui.backup.made')}>
          {busy ? <span className="spinner" /> : <Icon name="plus" />}{t('ui.backup.now')}
        </button>
      </div>
      {!list.data.items.length && <Empty icon="archive">{t('ui.backup.empty')}</Empty>}
      {list.data.items.map((b) => (
        <div className="row" key={b.id}>
          <span className="rowmain"><Icon name="archive" />{when(b.id)}</span>
          <small className="muted">{size(b.size)}</small>
          {!DEMO && <a className="btn" href={downloadUrl(kind, name, b.id)} download>{t('ui.backup.download')}</a>}
          <Confirm label={t('ui.backup.restore')} disabled={busy} onConfirm={() => act(() => api.restoreBackup(kind, name, b.id), 'ui.backup.restored')} />
          <Confirm label={t('ui.delete')} disabled={busy} onConfirm={() => act(() => api.deleteBackup(kind, name, b.id), 'ui.deleted')} />
        </div>
      ))}
      <p className="muted small">{t('ui.backup.note')}</p>
    </section>
  );
}

export function Backups({ sites }: { sites: Site[] }) {
  const { t } = useT();
  const databases = useLoad(api.databases, []);
  const [choice, setChoice] = useState('');
  const options = [
    ...sites.map((s) => ({ value: `sites/${s.domain}`, label: s.domain })),
    ...(databases.data ?? []).map((d) => ({ value: `databases/${d.name}`, label: `pl_${d.name}` })),
  ];
  const current = options.find((o) => o.value === choice) ?? options[0];
  const [kind, name] = (current?.value ?? '/').split('/') as [BackupKind, string];
  return (
    <>
      <div className="pagehead">
        <h1>{t('ui.nav.backups')}</h1>
        {current && (
          <select aria-label={t('ui.backup.of')} dir="ltr" value={current.value} onChange={(e) => setChoice(e.target.value)}>
            {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
          </select>
        )}
      </div>
      {current ? <Copies key={current.value} kind={kind} name={name} />
        : <section className="card"><Empty icon="archive">{t('ui.sites.empty')}</Empty></section>}
    </>
  );
}
