// In-memory stand-in used by the preview build. Nothing leaves the browser.
import { ApiError, type Api, type AuditEvent, type Backup, type CronJob, type Database, type FileEntry, type Site } from './api';

const now = () => Math.floor(Date.now() / 1000);
const wait = <T,>(value: T, ms = 250) => new Promise<T>((done) => setTimeout(() => done(value), ms));
const fail = (key: string) => Promise.reject(new ApiError(key));
const DOMAIN = /^(?=.{1,100}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z]{2,63}$/;

const make = (domain: string, days: number): Site => ({
  domain, aliases: [], enabled: true, tls: days > 0, cert_expires: days ? now() + days * 86400 : 0,
  git_url: '', git_branch: '', git_commit: '', created: now(),
  app_image: '', app_port: 0, backup_daily: false, last_backup: 0, app_data: '', hook: false,
});
let sites = [make('sharma-sweets.example', 71), make('verma-classes.example', 6), make('gupta-travels.example', 0)];
let databases: Database[] = [{ name: 'shop', created: now(), backup_daily: true, last_backup: now() - 7200 }];
const saved = new Map<string, { items: Backup[]; daily: boolean }>([
  ['sites/sharma-sweets.example', { items: [{ id: now() - 3600, size: 48213 }, { id: now() - 90000, size: 47890 }], daily: true }],
]);
const copies = (key: string) => saved.get(key) ?? saved.set(key, { items: [], daily: false }).get(key)!;
const files = new Map<string, string>();
const folders = new Set<string>();
const cron = new Map<string, CronJob[]>();
const events: AuditEvent[] = [
  { time: now() - 240, user: 'demo-admin', action: 'login', target: '-', outcome: 'ok' },
  { time: now() - 2300, user: 'demo-admin', action: 'issue_certificate', target: 'sharma-sweets.example', outcome: 'ok' },
];
const log = (action: string, target: string) => events.unshift({ time: now(), user: 'demo-admin', action, target, outcome: 'ok' });
for (const s of sites) files.set(`${s.domain}/index.php`, `<?php\necho '${s.domain}';\n`);

const find = (domain: string) => sites.find((s) => s.domain === domain);
const change = (domain: string, patch: Partial<Site>, action: string) => {
  const site = find(domain);
  if (!site) return fail('agent.error.not_found');
  Object.assign(site, patch);
  sites = [...sites];
  log(action, domain);
  return wait({ ...site });
};

export const demoApi: Api = {
  login: () => wait({ stage: 'code' as const }),
  code: () => wait({ name: 'demo-admin' }),
  logout: () => wait({}),
  me: () => fail('panel.error.signed_out'),
  overview: () => wait({
    stats: { load_percent: 23, memory_percent: 48, disk_percent: 61 },
    services: [{ name: 'nginx', active: true }, { name: 'php', active: true }],
    events: events.slice(0, 8),
  }),
  sites: () => wait(sites.map((s) => ({ ...s }))),
  createSite: (raw) => {
    const domain = raw.trim().toLowerCase();
    if (!DOMAIN.test(domain)) return fail('panel.error.invalid_input');
    if (find(domain)) return fail('agent.error.already_exists');
    const site = make(domain, 0);
    sites = [...sites, site];
    files.set(`${domain}/index.php`, `<?php\necho '${domain}';\n`);
    log('create_site', domain);
    return wait(site, 1400);
  },
  deleteSite: (domain) => { sites = sites.filter((s) => s.domain !== domain); log('delete_site', domain); return wait({}); },
  setEnabled: (domain, enabled) => change(domain, { enabled }, 'apply_site'),
  setAliases: (domain, aliases) => aliases.every((a) => DOMAIN.test(a)) ? change(domain, { aliases }, 'apply_site') : fail('panel.error.invalid_input'),
  certificate: (domain) => change(domain, { tls: true, cert_expires: now() + 90 * 86400 }, 'issue_certificate'),
  files: (domain, path) => {
    const prefix = `${domain}/${path ? `${path}/` : ''}`;
    const entries = new Map<string, FileEntry>();
    for (const [key, content] of [...files, ...[...folders].map((f) => [`${f}/`, ''] as const)]) {
      if (!key.startsWith(prefix)) continue;
      const rest = key.slice(prefix.length);
      const name = rest.split('/')[0];
      if (name) entries.set(name, { name, dir: rest.includes('/'), size: content.length, modified: now() });
    }
    return wait({ entries: [...entries.values()].sort((a, b) => Number(b.dir) - Number(a.dir) || a.name.localeCompare(b.name)) });
  },
  readFile: (domain, path) => wait({ content: files.get(`${domain}/${path}`) ?? '' }),
  writeFile: (domain, path, content) => { files.set(`${domain}/${path}`, content); log('file_write', domain); return wait({}); },
  deleteFile: (domain, path) => {
    const key = `${domain}/${path}`;
    files.delete(key); folders.delete(key);
    for (const k of files.keys()) if (k.startsWith(`${key}/`)) files.delete(k);
    log('file_delete', domain);
    return wait({});
  },
  makeFolder: (domain, path) => { folders.add(`${domain}/${path}`); return wait({}); },
  cron: (domain) => wait({ jobs: cron.get(domain) ?? [] }),
  setCron: (domain, jobs) => { cron.set(domain, jobs); log('cron_set', domain); return wait({}); },
  logs: (domain, kind) => wait({ text: kind === 'access' ? `203.0.113.7 - - "GET / HTTP/1.1" 200 254 ${domain}\n` : '' }),
  deploy: (domain, url, branch) => url.startsWith('https://')
    ? change(domain, { git_url: url, git_branch: branch, git_commit: '7fd1a60b01f91b314f59955a4e4d4e80d8edf11d' }, 'git_deploy')
    : fail('panel.error.invalid_input'),
  databases: () => wait([...databases]),
  createDatabase: (name) => {
    if (!/^[a-z][a-z0-9_]{0,31}$/.test(name)) return fail('panel.error.invalid_input');
    if (databases.some((d) => d.name === name)) return fail('agent.error.already_exists');
    databases = [...databases, { name, created: now(), backup_daily: false, last_backup: 0 }];
    log('create_database', name);
    return wait({ database: `pl_${name}`, user: `pl_${name}`, password: 'DemoOnlyNotARealPassword' });
  },
  deleteDatabase: (name) => { databases = databases.filter((d) => d.name !== name); log('drop_database', name); return wait({}); },
  backups: (kind, name) => { const c = copies(`${kind}/${name}`); return wait({ items: [...c.items], daily: c.daily }); },
  createBackup: (kind, name) => {
    const c = copies(`${kind}/${name}`);
    c.items = [{ id: now(), size: 45000 + Math.floor(Math.random() * 9000) }, ...c.items].slice(0, 7);
    log('backup_create', name);
    return wait({}, 900);
  },
  restoreBackup: (_, name) => { log('backup_restore', name); return wait({}, 900); },
  deleteBackup: (kind, name, id) => { const c = copies(`${kind}/${name}`); c.items = c.items.filter((b) => b.id !== id); log('backup_delete', name); return wait({}); },
  dailyBackup: (kind, name, daily) => { copies(`${kind}/${name}`).daily = daily; return wait({}); },
  app: (domain) => { const s = find(domain); return wait({ running: !!s?.app_image, image: s?.app_image ?? '', port: s?.app_port ?? 0 }); },
  enableHook: (domain) => change(domain, { hook: true }, 'hook_enable').then(() => ({ secret: 'DemoOnlyNotARealSecret', path: `/api/v1/hooks/git/${domain}` })),
  disableHook: (domain) => change(domain, { hook: false }, 'hook_disable'),
  wordpress: (domain) => { log('install_wordpress', domain); return wait({ database: 'pl_wp_demo' }, 1500); },
  deployApp: (domain, image, port, _env, data) => /^[a-z0-9][a-z0-9._/:-]*$/.test(image)
    ? change(domain, { app_image: image, app_port: port, app_data: data }, 'app_deploy')
    : fail('panel.error.invalid_input'),
  removeApp: (domain) => change(domain, { app_image: '', app_port: 0, app_data: '' }, 'app_remove'),
  appLogs: (domain) => wait({ text: `${domain} | listening\n` }),
};
