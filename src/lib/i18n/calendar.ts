/**
 * Подписи календаря: дни недели и месяцы.
 *
 * Берутся из словаря, а не из `Intl`: в ICU-сборке WebView2 нет данных для
 * части языков (`az`, `kk`), и `Intl.DateTimeFormat` молча отдаёт английские
 * названия — `Mon`, `M12` вместо `B.e.`, `Dekabr`. Словарь проекта так не
 * ломается и совпадает с остальными подписями интерфейса.
 */
import { t, type MessageKey } from "./index.svelte";

/** Короткие дни недели, начиная с понедельника. */
const WEEKDAY_KEYS: MessageKey[] = [
  "calendar.weekdayMon",
  "calendar.weekdayTue",
  "calendar.weekdayWed",
  "calendar.weekdayThu",
  "calendar.weekdayFri",
  "calendar.weekdaySat",
  "calendar.weekdaySun",
];

const MONTH_KEYS: MessageKey[] = [
  "calendar.monthJan",
  "calendar.monthFeb",
  "calendar.monthMar",
  "calendar.monthApr",
  "calendar.monthMay",
  "calendar.monthJun",
  "calendar.monthJul",
  "calendar.monthAug",
  "calendar.monthSep",
  "calendar.monthOct",
  "calendar.monthNov",
  "calendar.monthDec",
];

export function calendarWeekdays(): string[] {
  return WEEKDAY_KEYS.map((key) => t(key));
}

/** Название месяца (`0` = январь) на выбранном языке. */
export function calendarMonth(month: number): string {
  const key = MONTH_KEYS[month];
  return key ? t(key) : "";
}
