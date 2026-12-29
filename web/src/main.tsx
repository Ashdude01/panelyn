import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { LangContext, languageOf, type Lang } from './i18n';
import { store, ThemeProvider } from './theme';
import '@fontsource/plus-jakarta-sans/latin-400.css';
import '@fontsource/plus-jakarta-sans/latin-500.css';
import '@fontsource/plus-jakarta-sans/latin-600.css';
import '@fontsource/plus-jakarta-sans/latin-700.css';
import '@fontsource/anek-devanagari/devanagari-400.css';
import '@fontsource/anek-devanagari/devanagari-500.css';
import '@fontsource/anek-devanagari/devanagari-600.css';
import '@fontsource/anek-devanagari/devanagari-700.css';
import './styles.css';

declare global {
  const __PRODUCT_NAME__: string;
}

function Root() {
  const [lang, setLang] = useState<Lang>(() => languageOf(store.get('lang'))?.code ?? 'hi');
  useEffect(() => {
    store.set('lang', lang);
    document.documentElement.lang = lang;
    document.documentElement.dir = languageOf(lang)?.rtl ? 'rtl' : 'ltr';
    document.title = __PRODUCT_NAME__;
  }, [lang]);
  return (
    <LangContext.Provider value={{ lang, setLang }}>
      <ThemeProvider>
        <App />
      </ThemeProvider>
    </LangContext.Provider>
  );
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Root />
  </StrictMode>,
);
