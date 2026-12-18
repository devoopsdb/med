/**
 * Состояние языка и единственная точка перевода интерфейса.
 *
 * Язык — руна модуля, поэтому `t()` читает её во время отрисовки и подписи
 * перерисовываются при переключении. Файл обязан называться `.svelte.ts`:
 * только там разрешены руны вне компонентов.
 */
import { az } from "./az";
import { en } from "./en";
import { ru } from "./ru";

export type Locale = "az" | "ru" | "en";

/** Ключ сообщения: выводится из эталонного словаря рядом с `t()`, поэтому
 *  добавление ключа в `az.ts` сразу делает его допустимым аргументом перевода. */
export type MessageKey = keyof typeof az;

/** Порядок сегментов в переключателе. */
export const LOCALES: readonly Locale[] = ["az", "ru", "en"];

const DICTIONARIES: Record<Locale, Record<MessageKey, string>> = { az, ru, en };

const LOCALE_TAGS: Record<Locale, string> = {
  az: "az-AZ",
  ru: "ru-RU",
  en: "en-US",
};

let locale = $state<Locale>("az");

export function getLocale(): Locale {
  return locale;
}

export function isLocale(value: string): value is Locale {
  return value === "az" || value === "ru" || value === "en";
}

/** Меняет язык интерфейса и атрибут `lang` корневого элемента. */
export function setLocale(next: Locale): void {
  locale = next;
  if (typeof document !== "undefined") {
    document.documentElement.lang = next;
  }
}

export function localeTag(): string {
  return LOCALE_TAGS[locale];
}

/**
 * Перевод по ключу с подстановками вида `{name}`.
 * Неизвестная подстановка остаётся как есть, чтобы пропажа значения была видна.
 */
export function t(
  key: MessageKey,
  params?: Record<string, string | number>,
): string {
  const template = DICTIONARIES[locale][key] ?? key;
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (match, name: string) =>
    name in params ? String(params[name]) : match,
  );
}

type PluralForm = "one" | "few" | "many";
/**
 * Правила множественного числа: в азербайджанском форма одна, в английском
 * две, в русском три. Азербайджанская форма не меняется после числительного
 * (`5 ziyarət`), поэтому для неё берётся нейтральная форма `many`.
 */
const PLURAL_RULES: Record<Locale, (count: number) => PluralForm> = {
  az: () => "many",
  en: (count) => (count === 1 ? "one" : "many"),
  ru: (count) => {
    const absolute = Math.abs(count) % 100;
    const last = absolute % 10;
    if (absolute >= 11 && absolute <= 14) return "many";
    if (last === 1) return "one";
    if (last >= 2 && last <= 4) return "few";
    return "many";
  },
};

export function plural(
  count: number,
  forms: { one: string; few?: string; many: string },
): string {
  const form = PLURAL_RULES[locale](count);
  return pickPlural(form, forms).replace(/\{count\}/g, String(count));
}

function pickPlural(
  form: PluralForm,
  forms: { one: string; few?: string; many: string },
): string {
  if (form === "one") return forms.one;
  if (form === "few") return forms.few ?? forms.many;
  return forms.many;
}

/** Число с группировкой разрядов языка. */
export function formatNumber(value: number): string {
  return new Intl.NumberFormat(LOCALE_TAGS[locale]).format(value);
}

/** Температура с одним знаком: `36,6` для az/ru и `36.6` для en. */
export function formatTemperature(value: number): string {
  return new Intl.NumberFormat(LOCALE_TAGS[locale], {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(value);
}

/** Возраст полных лет из календарной даты `YYYY-MM-DD` на локальную дату `now`. */
export function formatAge(
  birthDate: string | null | undefined,
  now: Date = new Date(),
): string {
  if (!birthDate) return "";
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(birthDate);
  if (!match) return "";
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  let years = now.getFullYear() - year;
  const currentMonth = now.getMonth() + 1;
  const beforeBirthday =
    currentMonth < month || (currentMonth === month && now.getDate() < day);
  if (beforeBirthday) years -= 1;
  if (years < 0) return "";
  return plural(years, {
    one: t("age.one"),
    few: t("age.few"),
    many: t("age.many"),
  });
}
