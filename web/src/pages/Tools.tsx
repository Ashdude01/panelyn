// Pages that act on one site.
import { useState, type FormEvent } from 'react';
import { api, type CronJob, type FileEntry, type LogKind, type Site } from '../api';
import { Icon } from '../icons';
import { useT } from '../i18n';
import { Confirm, Empty, Loading, useAction, useLoad, useWhen } from '../ui';
import { SslBadge } from './Sites';

type Props = { site: Site; changed: (site: Site) => void };

function size(bytes: number) {
  return bytes < 1024 ? `${bytes} B` : bytes < 1024 * 1024 ? `${(bytes / 1024).toFixed(1)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function Files({ site }: Props) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [path, setPath] = useState('');
  const [open, setOpen] = useState<{ path: string; content: string } | null>(null);
  const [name, setName] = useState('');
  const list = useLoad(() => api.files(site.domain, path), [site.domain, path]);
  const join = (child: string) => (path ? `${path}/${child}` : child);
  const parts = path ? path.split('/') : [];
  const visit = (next: string) => { setOpen(null); setPath(next); };
  const openEntry = (entry: FileEntry) => {
    if (entry.dir) visit(join(entry.name));
    else void run(async () => setOpen({ path: join(entry.name), content: (await api.readFile(site.domain, join(entry.name))).content }));
  };
  const create = (folder: boolean) => {
    if (!name.trim()) return;
    void run(async () => {
      const target = join(name.trim());
      if (folder) await api.makeFolder(site.domain, target);
      else {
        if (list.data?.entries.some((e) => e.name === name.trim())) setOpen({ path: target, content: (await api.readFile(site.domain, target)).content });
        else { await api.writeFile(site.domain, target, ''); setOpen({ path: target, content: '' }); }
      }
      setName('');
      list.reload();
    });
  };

  if (open) {
    return (
      <section className="card">
        <div className="cardhead"><h3 dir="ltr">{open.path}</h3>
          <div className="actions">
            <button className="btn" onClick={() => setOpen(null)}>{t('ui.close')}</button>
            <button className="btn primary" disabled={busy} onClick={() => void run(async () => { await api.writeFile(site.domain, open.path, open.content); list.reload(); }, 'ui.saved')}>{t('ui.save')}</button>
          </div></div>
        <textarea className="editor" dir="ltr" spellCheck={false} aria-label={open.path} value={open.content} onChange={(e) => setOpen({ ...open, content: e.target.value })} />
      </section>
    );
  }
  return (
    <section className="card">
      <div className="crumbs" dir="ltr">
        <button className="link" onClick={() => visit('')}>public</button>
        {parts.map((part, i) => (<span key={i}>/ <button className="link" onClick={() => visit(parts.slice(0, i + 1).join('/'))}>{part}</button></span>))}
      </div>
      <form className="inline" onSubmit={(e) => { e.preventDefault(); create(false); }}>
        <input dir="ltr" value={name} placeholder={t('ui.files.name')} aria-label={t('ui.files.name')} onChange={(e) => setName(e.target.value)} />
        <button className="btn" disabled={busy}><Icon name="plus" />{t('ui.files.new_file')}</button>
        <button type="button" className="btn" disabled={busy} onClick={() => create(true)}><Icon name="folder" />{t('ui.files.new_folder')}</button>
      </form>
      {!list.data ? <Loading error={list.error} /> : (
        <>
          {!list.data.entries.length && <Empty icon="folder">{t('ui.files.empty')}</Empty>}
          {list.data.entries.map((entry) => (
            <div className="row" key={entry.name}>
              <button className="rowmain" onClick={() => openEntry(entry)}>
                <Icon name={entry.dir ? 'folder' : 'file'} /><bdi>{entry.name}</bdi>
              </button>
              <small className="muted">{entry.dir ? '' : size(entry.size)}</small>
              <Confirm label={t('ui.delete')} disabled={busy} onConfirm={() => void run(async () => { await api.deleteFile(site.domain, join(entry.name)); list.reload(); }, 'ui.deleted')} />
            </div>
          ))}
        </>
      )}
    </section>
  );
}

export function Domains({ site, changed }: Props) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [alias, setAlias] = useState('');
  const save = (aliases: string[]) => run(async () => changed(await api.setAliases(site.domain, aliases)), 'ui.saved');
  const add = (e: FormEvent) => {
    e.preventDefault();
    void save([...site.aliases, alias.trim().toLowerCase()]).then((ok) => ok && setAlias(''));
  };
  return (
    <section className="card">
      <div className="row"><span className="rowmain"><Icon name="globe" /><bdi>{site.domain}</bdi></span><span className="badge ok">{t('ui.domains.main')}</span></div>
      {site.aliases.map((a) => (
        <div className="row" key={a}><span className="rowmain"><Icon name="link" /><bdi>{a}</bdi></span>
          <Confirm label={t('ui.delete')} disabled={busy} onConfirm={() => void save(site.aliases.filter((x) => x !== a))} /></div>
      ))}
      <form className="inline" onSubmit={add}>
        <input required dir="ltr" value={alias} placeholder={`www.${site.domain}`} aria-label={t('ui.domains.alias')} onChange={(e) => setAlias(e.target.value)} />
        <button className="btn primary" disabled={busy}><Icon name="plus" />{t('ui.domains.add')}</button>
      </form>
      <p className="muted small">{t('ui.domains.dns_hint')}</p>
    </section>
  );
}

export function Ssl({ site, changed }: Props) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [accepted, setAccepted] = useState(false);
  const issue = (free: boolean) => void run(async () =>
    changed(await api.certificate(site.domain, free ? { kind: 'lets_encrypt', accept_terms: accepted } : { kind: 'self_signed' })), 'ui.ssl.issued');
  return (
    <>
      <section className="card"><div className="line"><span>{t('ui.ssl.status')}</span><SslBadge site={site} /></div></section>
      <section className="card">
        <h3>{t('ui.ssl.free')}</h3>
        <p className="muted">{t('ui.ssl.free_hint')}</p>
        <label className="tick"><input type="checkbox" checked={accepted} onChange={(e) => setAccepted(e.target.checked)} />
          <span>{t('ui.ssl.accept')} <a href="https://letsencrypt.org/repository/" target="_blank" rel="noreferrer">letsencrypt.org</a></span></label>
        <button className="btn primary" disabled={busy || !accepted} onClick={() => issue(true)}>{t('ui.ssl.get')}</button>
      </section>
      <section className="card">
        <h3>{t('ui.ssl.self')}</h3>
        <p className="muted">{t('ui.ssl.self_hint')}</p>
        <button className="btn" disabled={busy} onClick={() => issue(false)}>{t('ui.ssl.create_self')}</button>
      </section>
    </>
  );
}

export function Git({ site, changed }: Props) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [url, setUrl] = useState(site.git_url);
  const [branch, setBranch] = useState(site.git_branch || 'main');
  const deploy = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => changed(await api.deploy(site.domain, url.trim(), branch.trim())), 'ui.git.done');
  };
  return (
    <>
      <form className="card" onSubmit={deploy}>
        <label>{t('ui.git.url')}<input required dir="ltr" type="url" pattern="https://.*" placeholder="https://github.com/you/site.git" value={url} onChange={(e) => setUrl(e.target.value)} /></label>
        <label>{t('ui.git.branch')}<input required dir="ltr" value={branch} onChange={(e) => setBranch(e.target.value)} /></label>
        <p className="note"><Icon name="alert" />{t('ui.git.warning')}</p>
        <button className="btn primary" disabled={busy}>{busy && <span className="spinner" />}{t('ui.git.deploy')}</button>
      </form>
      {site.git_commit && <section className="card"><div className="line"><span>{t('ui.git.last')}</span><code dir="ltr">{site.git_commit.slice(0, 10)}</code></div></section>}
      <AutoDeploy site={site} changed={changed} />
    </>
  );
}

function AutoDeploy({ site, changed }: Props) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [made, setMade] = useState<{ secret: string; path: string } | null>(null);
  return (
    <section className="card">
      <div className="cardhead"><h3>{t('ui.hook.title')}</h3><span className={site.hook ? 'badge ok' : 'badge'}>{t(site.hook ? 'ui.service.on' : 'ui.service.off')}</span></div>
      <p className="muted">{t(site.git_url ? 'ui.hook.help' : 'ui.hook.first')}</p>
      {made && (
        <dl className="pairs" dir="ltr">
          <dt>URL</dt><dd>{`${location.origin}${made.path}`}</dd>
          <dt>Secret</dt><dd>{made.secret}</dd>
        </dl>
      )}
      <div className="actions">
        <button className="btn primary" disabled={busy || !site.git_url} onClick={() => void run(async () => { setMade(await api.enableHook(site.domain)); changed({ ...site, hook: true }); })}>
          {t(site.hook ? 'ui.hook.renew' : 'ui.hook.enable')}
        </button>
        {site.hook && <Confirm label={t('ui.hook.disable')} disabled={busy} onConfirm={() => void run(async () => { await api.disableHook(site.domain); setMade(null); changed({ ...site, hook: false }); }, 'ui.saved')} />}
      </div>
    </section>
  );
}

export function Cron({ site }: Props) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [schedule, setSchedule] = useState('*/5 * * * *');
  const [command, setCommand] = useState('');
  const jobs = useLoad(() => api.cron(site.domain), [site.domain]);
  const save = (next: CronJob[]) => run(async () => { await api.setCron(site.domain, next); jobs.reload(); }, 'ui.saved');
  if (!jobs.data) return <Loading error={jobs.error} />;
  const list = jobs.data.jobs;
  return (
    <section className="card">
      {!list.length && <Empty icon="clock">{t('ui.cron.empty')}</Empty>}
      {list.map((job, i) => (
        <div className="row" key={`${job.schedule}-${job.command}-${i}`}>
          <code dir="ltr">{job.schedule}</code><code className="grow" dir="ltr">{job.command}</code>
          <Confirm label={t('ui.delete')} disabled={busy} onConfirm={() => void save(list.filter((_, x) => x !== i))} />
        </div>
      ))}
      <form className="inline" onSubmit={(e) => { e.preventDefault(); void save([...list, { schedule: schedule.trim(), command: command.trim() }]).then((ok) => ok && setCommand('')); }}>
        <input className="short" required dir="ltr" aria-label={t('ui.cron.schedule')} value={schedule} onChange={(e) => setSchedule(e.target.value)} />
        <input required dir="ltr" aria-label={t('ui.cron.command')} placeholder="php /path/to/script.php" value={command} onChange={(e) => setCommand(e.target.value)} />
        <button className="btn primary" disabled={busy}><Icon name="plus" />{t('ui.cron.add')}</button>
      </form>
      <p className="muted small">{t('ui.cron.hint')}</p>
    </section>
  );
}

export function Logs({ site }: Props) {
  const { t } = useT();
  const when = useWhen();
  const [kind, setKind] = useState<LogKind>('access');
  const log = useLoad(async () => ({ ...(await api.logs(site.domain, kind)), at: Date.now() / 1000 }), [site.domain, kind]);
  return (
    <section className="card">
      <div className="cardhead">
        <div className="segment">
          {(['access', 'error'] as const).map((k) => (<button key={k} aria-pressed={kind === k} onClick={() => setKind(k)}>{t(k === 'access' ? 'ui.logs.access' : 'ui.logs.error')}</button>))}
        </div>
        <button className="btn" onClick={log.reload}>{t('ui.refresh')}</button>
      </div>
      {!log.data ? <Loading error={log.error} /> : log.data.text
        ? <pre className="log" dir="ltr">{log.data.text}</pre>
        : <Empty icon="list">{t('ui.logs.empty')}</Empty>}
      {log.data && <p className="muted small">{when(log.data.at)}</p>}
    </section>
  );
}
