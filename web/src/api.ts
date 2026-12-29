import { demoApi } from './demo';

export type Site = {
  domain: string; aliases: string[]; enabled: boolean; tls: boolean; cert_expires: number;
  git_url: string; git_branch: string; git_commit: string; created: number;
  app_image: string; app_port: number; backup_daily: boolean; last_backup: number;
  app_data: string; hook: boolean;
};
export type FileEntry = { name: string; dir: boolean; size: number; modified: number };
export type CronJob = { schedule: string; command: string };
export type Database = { name: string; created: number; backup_daily: boolean; last_backup: number };
export type Backup = { id: number; size: number };
export type BackupKind = 'sites' | 'databases';
export type AppState = { running: boolean; image: string; port: number };
export type EnvVar = { name: string; value: string };
export type NewDatabase = { database: string; user: string; password: string };
export type AuditEvent = { time: number; user: string; action: string; target: string; outcome: string };
export type Overview = {
  stats: { load_percent: number; memory_percent: number; disk_percent: number };
  services: { name: string; active: boolean }[];
  events: AuditEvent[];
};
export type Login = { stage: 'code' } | { stage: 'enroll'; secret: string; uri: string };
export type Authority = { kind: 'self_signed' } | { kind: 'lets_encrypt'; accept_terms: boolean };
export type LogKind = 'access' | 'error';

/** Errors carry a message key that the UI translates. */
export class ApiError extends Error {
  constructor(public key: string) { super(key); }
}

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api/v1${path}`, {
      method,
      credentials: 'same-origin',
      headers: { 'x-panel-request': '1', ...(body === undefined ? {} : { 'content-type': 'application/json' }) },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw new ApiError('ui.error.offline');
  }
  const data = await response.json().catch(() => null);
  if (!response.ok) throw new ApiError(data?.error ?? 'panel.error.internal');
  return data as T;
}

const site = (domain: string) => `/sites/${encodeURIComponent(domain)}`;
const backups = (kind: BackupKind, name: string) => `/backups/${kind}/${encodeURIComponent(name)}`;
const at = (domain: string, what: string, path: string) => `${site(domain)}/${what}?path=${encodeURIComponent(path)}`;

const httpApi = {
  login: (username: string, password: string) => call<Login>('POST', '/login', { username, password }),
  code: (code: string) => call<{ name: string }>('POST', '/login/code', { code }),
  logout: () => call('POST', '/logout'),
  me: () => call<{ name: string }>('GET', '/me'),
  overview: () => call<Overview>('GET', '/overview'),
  sites: () => call<Site[]>('GET', '/sites'),
  createSite: (domain: string) => call<Site>('POST', '/sites', { domain }),
  deleteSite: (domain: string) => call('DELETE', site(domain)),
  setEnabled: (domain: string, enabled: boolean) => call<Site>('PUT', `${site(domain)}/enabled`, { enabled }),
  setAliases: (domain: string, aliases: string[]) => call<Site>('PUT', `${site(domain)}/aliases`, { aliases }),
  certificate: (domain: string, authority: Authority) => call<Site>('POST', `${site(domain)}/certificate`, authority),
  files: (domain: string, path: string) => call<{ entries: FileEntry[] }>('GET', at(domain, 'files', path)),
  readFile: (domain: string, path: string) => call<{ content: string }>('GET', at(domain, 'file', path)),
  writeFile: (domain: string, path: string, content: string) => call('PUT', at(domain, 'file', path), { content }),
  deleteFile: (domain: string, path: string) => call('DELETE', at(domain, 'file', path)),
  makeFolder: (domain: string, path: string) => call('POST', at(domain, 'folder', path)),
  cron: (domain: string) => call<{ jobs: CronJob[] }>('GET', `${site(domain)}/cron`),
  setCron: (domain: string, jobs: CronJob[]) => call('PUT', `${site(domain)}/cron`, { jobs }),
  logs: (domain: string, kind: LogKind) => call<{ text: string }>('GET', `${site(domain)}/logs?kind=${kind}`),
  deploy: (domain: string, url: string, branch: string) => call<Site>('POST', `${site(domain)}/deploy`, { url, branch }),
  databases: () => call<Database[]>('GET', '/databases'),
  createDatabase: (name: string) => call<NewDatabase>('POST', '/databases', { name }),
  deleteDatabase: (name: string) => call('DELETE', `/databases/${encodeURIComponent(name)}`),
  backups: (kind: BackupKind, name: string) => call<{ items: Backup[]; daily: boolean }>('GET', backups(kind, name)),
  createBackup: (kind: BackupKind, name: string) => call('POST', backups(kind, name)),
  restoreBackup: (kind: BackupKind, name: string, id: number) => call('POST', `${backups(kind, name)}/${id}`),
  deleteBackup: (kind: BackupKind, name: string, id: number) => call('DELETE', `${backups(kind, name)}/${id}`),
  dailyBackup: (kind: BackupKind, name: string, daily: boolean) => call('PUT', backups(kind, name), { daily }),
  app: (domain: string) => call<AppState>('GET', `${site(domain)}/app`),
  deployApp: (domain: string, image: string, port: number, env: EnvVar[], data: string) => call<Site>('POST', `${site(domain)}/app`, { image, port, env, data }),
  enableHook: (domain: string) => call<{ secret: string; path: string }>('POST', `${site(domain)}/hook`),
  disableHook: (domain: string) => call('DELETE', `${site(domain)}/hook`),
  wordpress: (domain: string) => call<{ database: string }>('POST', `${site(domain)}/wordpress`),
  removeApp: (domain: string) => call<Site>('DELETE', `${site(domain)}/app`),
  appLogs: (domain: string) => call<{ text: string }>('GET', `${site(domain)}/app/logs`),
};

/** The browser downloads it with the session cookie. */
export const downloadUrl = (kind: BackupKind, name: string, id: number) => `/api/v1${backups(kind, name)}/${id}`;

export type Api = typeof httpApi;
export const DEMO = import.meta.env.VITE_DEMO === '1';
export const api: Api = DEMO ? demoApi : httpApi;
