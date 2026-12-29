import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from 'react';
import { ApiError } from './api';
import { Icon, type IconName } from './icons';
import { languageOf, useT, type Key, type Values } from './i18n';
import en from '../../locales/en.json';

export const ToastContext = createContext<(message: string, bad?: boolean) => void>(() => {});

/** Translates a key that arrived at run time, such as an error code. */
export function useText() {
  const { t } = useT();
  return (key: string, values?: Values) => (key in en ? t(key as Key, values) : key);
}

/** Loads data when `deps` change and lets the caller reload it. */
export function useLoad<T>(load: () => Promise<T>, deps: unknown[]) {
  const [state, setState] = useState<{ data?: T; error?: string }>({});
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    let current = true;
    load().then(
      (data) => current && setState({ data }),
      (e) => current && setState({ error: e instanceof ApiError ? e.key : 'panel.error.internal' }),
    );
    return () => { current = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, turn]);
  return { ...state, reload: useCallback(() => setTurn((n) => n + 1), []) };
}

/** Runs a change, shows its result and reports whether it worked. */
export function useAction() {
  const toast = useContext(ToastContext);
  const text = useText();
  const [busy, setBusy] = useState(false);
  const run = async (work: () => Promise<unknown>, done?: Key) => {
    setBusy(true);
    try {
      await work();
      if (done) toast(text(done));
      return true;
    } catch (e) {
      toast(text(e instanceof ApiError ? e.key : 'panel.error.internal'), true);
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { busy, run };
}

export function Loading({ error }: { error?: string }) {
  const text = useText();
  return error ? <p className="card error" role="alert">{text(error)}</p> : <div className="skeleton" aria-busy="true" />;
}

export function Empty({ icon, children }: { icon: IconName; children: ReactNode }) {
  return <div className="empty"><span className="chip huge"><Icon name={icon} /></span><p>{children}</p></div>;
}

/** Destructive actions take two clicks. */
export function Confirm({ label, onConfirm, disabled }: { label: string; onConfirm: () => void; disabled?: boolean }) {
  const { t } = useT();
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    if (!armed) return;
    const timer = setTimeout(() => setArmed(false), 4000);
    return () => clearTimeout(timer);
  }, [armed]);
  return (
    <button type="button" className={armed ? 'btn danger armed' : 'btn danger'} disabled={disabled}
      onClick={() => (armed ? (setArmed(false), onConfirm()) : setArmed(true))}>
      {armed ? t('ui.confirm') : label}
    </button>
  );
}

export function useWhen() {
  const { lang } = useT();
  const format = new Intl.DateTimeFormat(languageOf(lang)?.locale ?? 'en-IN', { dateStyle: 'medium', timeStyle: 'short' });
  return (seconds: number) => format.format(seconds * 1000);
}

export const daysLeft = (expires: number) => Math.max(0, Math.ceil((expires - Date.now() / 1000) / 86400));
