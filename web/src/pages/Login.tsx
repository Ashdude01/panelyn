import { useState, type FormEvent } from 'react';
import { api, DEMO, type Login as Stage } from '../api';
import { ThemeButton } from '../App';
import { LanguagePicker } from '../LanguagePicker';
import { Icon, Logo } from '../icons';
import { useT, type Key } from '../i18n';
import { useAction } from '../ui';

export function Login({ done }: { done: (name: string) => void }) {
  const { t } = useT();
  const { busy, run } = useAction();
  const [username, setUsername] = useState(DEMO ? 'demo-admin' : '');
  const [password, setPassword] = useState(DEMO ? 'sample-only' : '');
  const [code, setCode] = useState(DEMO ? '123456' : '');
  const [stage, setStage] = useState<Stage | null>(null);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      if (!stage) setStage(await api.login(username, password));
      else done((await api.code(code)).name);
    });
  };
  return (
    <div className="login">
      <section className="hero">
        <div className="brand"><Logo /><span>{__PRODUCT_NAME__}</span></div>
        <h2>{t('ui.login.hero')}</h2>
        <ul>
          {(['bolt', 'shield', 'globe'] as const).map((icon, i) => (
            <li key={icon}><Icon name={icon} />{t(`ui.login.point${i + 1}` as Key)}</li>
          ))}
        </ul>
      </section>
      <section className="signin">
        <div className="signin-tools"><LanguagePicker /><ThemeButton /></div>
        {/* The preview build uses fixed sample values that cannot be edited or sent. */}
        <form onSubmit={submit}>
          <h1>{t(stage ? 'ui.login.code_title' : 'ui.login.title')}</h1>
          {!stage && (
            <>
              <label>{t('ui.login.username')}<input key="u" required autoFocus autoComplete="username" readOnly={DEMO} value={username} onChange={(e) => setUsername(e.target.value)} /></label>
              <label>{t('ui.login.password')}<input key="p" required type="password" autoComplete="current-password" readOnly={DEMO} value={password} onChange={(e) => setPassword(e.target.value)} /></label>
            </>
          )}
          {stage?.stage === 'enroll' && (
            <div className="secret">
              <p>{t('ui.login.enroll')}</p>
              <code dir="ltr">{stage.secret.match(/.{1,4}/g)?.join(' ')}</code>
              <a href={stage.uri}>{t('ui.login.open_app')}</a>
            </div>
          )}
          {stage && (
            <label>{t('ui.login.code')}<input key="c" className="code" required autoFocus inputMode="numeric" autoComplete="one-time-code" pattern="[0-9]{6}" maxLength={6} readOnly={DEMO} value={code} onChange={(e) => setCode(e.target.value)} /></label>
          )}
          <button className="btn primary wide" disabled={busy}>{t(stage ? 'ui.login.sign_in' : 'ui.login.next')}<Icon name="arrow" /></button>
          {DEMO && <p className="muted small">{t('ui.login.demo_hint')}</p>}
        </form>
      </section>
    </div>
  );
}
