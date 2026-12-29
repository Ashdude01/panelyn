import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import { Icon } from './icons';
import { useT, type Key } from './i18n';

export const ACCENTS = ['violet', 'ocean', 'emerald', 'saffron', 'rose', 'graphite'] as const;
export const MODES = ['light', 'dark', 'system'] as const;
export type Accent = (typeof ACCENTS)[number];
export type Mode = (typeof MODES)[number];

/** Storage can be blocked (for example inside a sandboxed frame). */
export const store = {
  get: (key: string) => { try { return localStorage.getItem(key); } catch { return null; } },
  set: (key: string, value: string) => { try { localStorage.setItem(key, value); } catch { /* not saved */ } },
};

const ThemeContext = createContext({
  mode: 'system' as Mode, accent: 'violet' as Accent,
  setMode: (_: Mode) => {}, setAccent: (_: Accent) => {},
});

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [mode, setMode] = useState<Mode>(() => MODES.find((m) => m === store.get('mode')) ?? 'system');
  const [accent, setAccent] = useState<Accent>(() => ACCENTS.find((a) => a === store.get('accent')) ?? 'violet');
  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const apply = () => {
      const root = document.documentElement;
      root.dataset.mode = mode === 'system' ? (media.matches ? 'dark' : 'light') : mode;
      root.dataset.accent = accent;
    };
    apply();
    store.set('mode', mode);
    store.set('accent', accent);
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [mode, accent]);
  return <ThemeContext.Provider value={{ mode, accent, setMode, setAccent }}>{children}</ThemeContext.Provider>;
}

export function ThemePicker() {
  const { mode, accent, setMode, setAccent } = useContext(ThemeContext);
  const { t } = useT();
  const icon = { light: 'sun', dark: 'moon', system: 'monitor' } as const;
  return (
    <div className="picker">
      <p className="label">{t('ui.theme.mode')}</p>
      <div className="segment">
        {MODES.map((m) => (
          <button key={m} aria-pressed={mode === m} onClick={() => setMode(m)}>
            <Icon name={icon[m]} />{t(`ui.theme.${m}` as Key)}
          </button>
        ))}
      </div>
      <p className="label">{t('ui.theme.palette')}</p>
      <div className="swatches">
        {ACCENTS.map((a) => (
          <button key={a} data-swatch={a} aria-pressed={accent === a} onClick={() => setAccent(a)}>
            <i />{t(`ui.theme.${a}` as Key)}
          </button>
        ))}
      </div>
    </div>
  );
}
