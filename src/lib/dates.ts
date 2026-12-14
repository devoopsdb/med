import type { MessageKey } from "./i18n/az";

const pad2 = (value: number) => String(value).padStart(2, "0");

/** Local `YYYY-MM-DDTHH:MM:SS` without a UTC offset. */
export function toLocalIso(date: Date): string {
  return (
    `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}` +
    `T${pad2(date.getHours())}:${pad2(date.getMinutes())}:${pad2(date.getSeconds())}`
  );
}

/** Local `YYYY-MM-DD`. */
export function toLocalDateIso(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

/** Сегодняшняя локальная дата — верхняя граница для контрола даты. */
export function todayIso(): string {
  return toLocalDateIso(new Date());
}

/** Текущее локальное время `ЧЧ:ММ` для контрола времени. */
export function nowTimeHm(): string {
  const now = new Date();
  return `${pad2(now.getHours())}:${pad2(now.getMinutes())}`;
}

/** Разбирает хранимый `YYYY-MM-DDTHH:MM:SS` на значения двух контролов. */
export function splitIssued(iso: string): { date: string; time: string } {
  const match = /^(\d{4}-\d{2}-\d{2})T(\d{2}):(\d{2})/.exec(iso);
  if (!match) return { date: todayIso(), time: nowTimeHm() };
  return { date: match[1], time: `${match[2]}:${match[3]}` };
}

/** Две цифры с ведущим нулём. */
export function formatTimeHm(hours: number, minutes: number): string {
  return `${pad2(hours)}:${pad2(minutes)}`;
}

/**
 * Маска ввода времени: цифры распределяются в часы, пока префикс образует
 * допустимый час (`<= 23`), иначе цифра переходит в минуты.
 * Минуты не добиваются нулём, чтобы набор шёл посимвольно; вид `ЧЧ:ММ`
 * доводит `parseTimeHm` на `blur`.
 */
export function maskTimeDigits(raw: string): string {
  const digits = raw.replace(/\D/g, "").slice(0, 4);
  if (!digits) return "";
  const { hours, minutes } = splitTimeDigits(digits);
  return minutes ? `${pad2(Number(hours))}:${minutes}` : hours;
}

function splitTimeDigits(digits: string): { hours: string; minutes: string } {
  if (digits.length <= 2) {
    // Две цифры, не образующие час (`55`), читаются как «час, минута».
    if (digits.length === 2 && Number(digits) > 23) {
      return { hours: digits[0], minutes: digits[1] };
    }
    return { hours: digits, minutes: "" };
  }
  const head = digits.slice(0, 2);
  // В трёхзначном вводе недопустимая пара (`905`) сдвигается на `9:05`.
  // Четыре цифры однозначны: `2460` остаётся недопустимым и не «исправляется».
  if (digits.length === 3 && Number(head) > 23) {
    return { hours: digits[0], minutes: digits.slice(1) };
  }
  return { hours: head, minutes: digits.slice(2) };
}

/** `ЧЧ:ММ` из ручного ввода; `null`, если время недопустимо. */
export function parseTimeHm(text: string): string | null {
  const match = /^(\d{1,2}):(\d{1,2})$/.exec(text.trim());
  if (!match) return null;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (hours > 23 || minutes > 59) return null;
  return formatTimeHm(hours, minutes);
}

export interface DateTimeParse {
  iso?: string;
  /** Ключ сообщения: текст подставляет компонент на языке интерфейса. */
  error?: MessageKey;
}

/**
 * Собирает значения календаря и контрола времени в локальный ISO-8601.
 * Сохраняет инварианты ручного ввода: существующая календарная дата,
 * корректное время, не в будущем.
 */
export function combineDateTime(date: string, time: string): DateTimeParse {
  const dateMatch = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date.trim());
  const timeMatch = /^(\d{2}):(\d{2})$/.exec(time.trim());
  if (!dateMatch || !timeMatch) {
    return { error: "dates.errDateTime" };
  }

  const year = Number(dateMatch[1]);
  const month = Number(dateMatch[2]);
  const day = Number(dateMatch[3]);
  const hours = Number(timeMatch[1]);
  const minutes = Number(timeMatch[2]);

  if (hours > 23 || minutes > 59) {
    return { error: "dates.errTime" };
  }
  if (!calendarDate(year, month, day)) {
    return { error: "dates.errDate" };
  }

  const iso = `${dateMatch[1]}-${dateMatch[2]}-${dateMatch[3]}T${pad2(hours)}:${pad2(minutes)}:00`;
  if (iso > toLocalIso(new Date())) {
    return { error: "dates.errFuture" };
  }

  return { iso };
}

/** `ДД.ММ.ГГГГ ЧЧ:ММ` from a stored local ISO timestamp. */
export function formatIssuedDisplay(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(iso);
  if (!match) return iso;
  return `${match[3]}.${match[2]}.${match[1]} ${match[4]}:${match[5]}`;
}

function calendarDate(year: number, month: number, day: number): Date | null {
  const date = new Date(year, month - 1, day, 0, 0, 0, 0);
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return date;
}

/** Strict `ДД.ММ.ГГГГ` parser returning a local `YYYY-MM-DD` date. */
export function parseDisplayDate(value: string): string | null {
  const match = /^(\d{2})\.(\d{2})\.(\d{4})$/.exec(value.trim());
  if (!match) return null;
  const day = Number(match[1]);
  const month = Number(match[2]);
  const year = Number(match[3]);
  const date = calendarDate(year, month, day);
  if (!date) return null;
  return `${year}-${pad2(month)}-${pad2(day)}`;
}

/** `ДД.ММ.ГГГГ` from a local `YYYY-MM-DD` date. */
export function formatDisplayDate(isoDate: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate);
  if (!match) return isoDate;
  return `${match[3]}.${match[2]}.${match[1]}`;
}

