// Порядок позиций в срезах отчёта. Правило задано бэкендом: `az_compare` и
// `grade_key` в `src-tauri/src/text.rs` и `src-tauri/src/dictionaries.rs`.
// Страница сортирует копию ряда под выбранную метрику, поэтому при равенстве
// обеих метрик она обязана воспроизвести то же правило, а не сравнивать строки
// по коду символа: `Ş` (U+015E) иначе оказался бы после `Z`, а `10А` — раньше
// `8А`. Изменение порядка на бэкенде требует такой же правки здесь.

/** Официальный порядок букв азербайджанского алфавита — как `AZ_ALPHABET`. */
const AZ_ALPHABET = [
  "a",
  "b",
  "c",
  "ç",
  "d",
  "e",
  "ə",
  "f",
  "g",
  "ğ",
  "h",
  "x",
  "ı",
  "i",
  "j",
  "k",
  "q",
  "l",
  "m",
  "n",
  "o",
  "ö",
  "p",
  "r",
  "s",
  "ş",
  "t",
  "u",
  "ü",
  "v",
  "y",
  "z",
];

/** Повторяет `normalize_display`: схлопывает пробелы, срезает края. */
function normalizeDisplay(value: string): string {
  return value.split(/\s+/).filter(Boolean).join(" ");
}

/**
 * Складывание регистра для поиска по справочнику: повторяет `normalize_key` в
 * `src-tauri/src/text.rs`. Четыре i-графемы (`İ`, `I`, `ı`, `i`) дают `i`,
 * остальное — `toLowerCase`. Без этого `"İnci".toLowerCase()` даёт `i` плюс
 * U+0307, и ввод «inci» не находит запись.
 *
 * Это не `azSortKey`: там `ı` и `i` обязаны остаться разными позициями (12 и 13),
 * иначе поедет алфавитный порядок.
 */
export function foldKey(value: string): string {
  let key = "";
  for (const ch of normalizeDisplay(value)) {
    key += ch === "İ" || ch === "I" || ch === "ı" || ch === "i" ? "i" : ch.toLowerCase();
  }
  return key;
}

/**
 * Ключ сортировки: цифры — ранг 0, буквы алфавита — ранг 1 по позиции,
 * остальное — ранг 2 по коду символа в нижнем регистре.
 */
function azSortKey(value: string): Array<[number, number]> {
  return Array.from(normalizeDisplay(value)).map((ch): [number, number] => {
    if (ch >= "0" && ch <= "9") {
      return [0, ch.charCodeAt(0) - 48];
    }
    // `toLowerCase` у `İ` даёт два символа; `az_sort_key` берёт первый.
    const lower = Array.from(ch.toLowerCase())[0] ?? ch;
    const index = AZ_ALPHABET.indexOf(lower);
    if (index >= 0) {
      return [1, index];
    }
    return [2, lower.charCodeAt(0)];
  });
}

/** Сравнение двух значений в азербайджанском порядке (`az_compare`). */
export function azCompare(left: string, right: string): number {
  const a = azSortKey(left);
  const b = azSortKey(right);
  const length = Math.min(a.length, b.length);
  for (let index = 0; index < length; index += 1) {
    if (a[index][0] !== b[index][0]) {
      return a[index][0] - b[index][0];
    }
    if (a[index][1] !== b[index][1]) {
      return a[index][1] - b[index][1];
    }
  }
  return a.length - b.length;
}

/**
 * Ключ класса: ведущее число, затем остаток (буква). `10А` сравнивается как
 * число, поэтому идёт после `8А`. Показать как `10А` уходит в конец — как
 * `grade_key` для нераспознанного значения.
 */
function gradeKey(value: string): [number, string] {
  const digits = /^\d+/.exec(value)?.[0] ?? "";
  if (digits === "") {
    return [Number.MAX_SAFE_INTEGER, value];
  }
  const rest = value.slice(digits.length).replace(/^[ -]+/, "");
  if (Array.from(rest).length > 1) {
    return [Number.MAX_SAFE_INTEGER, value];
  }
  return [Number.parseInt(digits, 10) || Number.MAX_SAFE_INTEGER, rest];
}

/** Сравнение классов по естественному порядку (`grade_key`). */
export function gradeCompare(left: string, right: string): number {
  const a = gradeKey(left);
  const b = gradeKey(right);
  if (a[0] !== b[0]) {
    return a[0] - b[0];
  }
  if (a[1] === b[1]) {
    return 0;
  }
  return a[1] < b[1] ? -1 : 1;
}
