// Fails when a language is missing a message or a message is not valid ICU.
import { readdirSync, readFileSync } from 'node:fs';
import { IntlMessageFormat } from 'intl-messageformat';

const load = (l) => JSON.parse(readFileSync(new URL(`../locales/${l}.json`, import.meta.url), 'utf8'));
const all = Object.fromEntries(
  readdirSync(new URL('../locales/', import.meta.url)).filter((f) => f.endsWith('.json'))
    .map((f) => [f.slice(0, -5), load(f.slice(0, -5))]),
);
const keys = new Set(Object.values(all).flatMap(Object.keys));
const problems = [];
for (const [lang, messages] of Object.entries(all)) {
  for (const key of keys) {
    if (!messages[key]) problems.push(`${lang}: missing ${key}`);
    else try { new IntlMessageFormat(messages[key], lang); } catch { problems.push(`${lang}: bad ICU ${key}`); }
  }
}
if (problems.length) { console.error(problems.join('\n')); process.exit(1); }
console.log(`i18n ok: ${keys.size} messages in ${Object.keys(all).length} languages`);
