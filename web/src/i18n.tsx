import { IntlMessageFormat } from 'intl-messageformat';
import { createContext, useContext } from 'react';
import ar from '../../locales/ar.json';
import de from '../../locales/de.json';
import en from '../../locales/en.json';
import es from '../../locales/es.json';
import fr from '../../locales/fr.json';
import hi from '../../locales/hi.json';
import it from '../../locales/it.json';
import ja from '../../locales/ja.json';
import ko from '../../locales/ko.json';
import pt from '../../locales/pt.json';
import ru from '../../locales/ru.json';
import tr from '../../locales/tr.json';
import zh from '../../locales/zh.json';

/** Each language is listed under its own name, so its speakers can find it. */
export const LANGUAGES = [
  { code: 'en', name: 'English', english: 'English', locale: 'en-IN', rtl: false },
  { code: 'hi', name: 'हिंदी', english: 'Hindi', locale: 'hi-IN', rtl: false },
  { code: 'es', name: 'Español', english: 'Spanish', locale: 'es-ES', rtl: false },
  { code: 'fr', name: 'Français', english: 'French', locale: 'fr-FR', rtl: false },
  { code: 'de', name: 'Deutsch', english: 'German', locale: 'de-DE', rtl: false },
  { code: 'it', name: 'Italiano', english: 'Italian', locale: 'it-IT', rtl: false },
  { code: 'pt', name: 'Português', english: 'Portuguese', locale: 'pt-BR', rtl: false },
  { code: 'ru', name: 'Русский', english: 'Russian', locale: 'ru-RU', rtl: false },
  { code: 'tr', name: 'Türkçe', english: 'Turkish', locale: 'tr-TR', rtl: false },
  { code: 'ar', name: 'العربية', english: 'Arabic', locale: 'ar', rtl: true },
  { code: 'zh', name: '中文', english: 'Chinese', locale: 'zh-CN', rtl: false },
  { code: 'ja', name: '日本語', english: 'Japanese', locale: 'ja-JP', rtl: false },
  { code: 'ko', name: '한국어', english: 'Korean', locale: 'ko-KR', rtl: false },
] as const;

export type Lang = (typeof LANGUAGES)[number]['code'];
export type Key = keyof typeof en;
export type Values = Record<string, string | number>;
// The type makes the build fail if any language is missing a message.
const messages: Record<Lang, Record<Key, string>> = { en, hi, es, fr, de, it, pt, ru, tr, ar, zh, ja, ko };

export const languageOf = (code: string | null) => LANGUAGES.find((l) => l.code === code);

export function translate(lang: Lang, key: Key, values?: Values): string {
  return String(new IntlMessageFormat(messages[lang][key], lang).format(values));
}

export const LangContext = createContext<{ lang: Lang; setLang: (l: Lang) => void }>({
  lang: 'hi',
  setLang: () => {},
});

export function useT() {
  const { lang, setLang } = useContext(LangContext);
  return { lang, setLang, t: (key: Key, values?: Values) => translate(lang, key, values) };
}
