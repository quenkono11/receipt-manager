import en from './locales/en.js';
import de from './locales/de.js';

export type Lang = 'en' | 'de';

const dictionaries: Record<Lang, Record<string, string>> = { en, de };
let lang: Lang = 'en';

export function setLang(value: string): void {
  lang = value === 'de' ? 'de' : 'en';
  if (typeof document !== 'undefined') document.documentElement.lang = lang;
}
export const getLang = (): Lang => lang;
export const locale = (): string => (lang === 'de' ? 'de-DE' : 'en-GB');

// t('key', { name: 'x' }) replaces {name} in the translated string.
export function t(key: string, params?: Record<string, string | number>): string {
  let s = dictionaries[lang][key] ?? dictionaries.en[key] ?? key;
  if (params) for (const k of Object.keys(params)) s = s.split(`{${k}}`).join(String(params[k]));
  return s;
}

// tp('list.count', 3) uses 'list.count_one' / 'list.count_other' via Intl.PluralRules.
export function tp(key: string, n: number, params: Record<string, string | number> = {}): string {
  const form = new Intl.PluralRules(locale()).select(n) === 'one' ? 'one' : 'other';
  return t(`${key}_${form}`, { n, ...params });
}

export const allLocales = dictionaries;