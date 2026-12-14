import { describe, expect, it } from "vitest";
import { az } from "./az";
import { en } from "./en";
import { ru } from "./ru";

/**
 * Страж локализации: ловит русскую строку, забытую в шаблоне или в коде.
 *
 * Исходники читаются средствами Vite (`?raw`), а не `node:fs`, чтобы проверка
 * работала в том же окружении, что и остальные тесты, и не требовала @types/node.
 */
const SOURCES = import.meta.glob("../../**/*.{svelte,ts}", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

const CYRILLIC = /[\u0400-\u04FF]/;

/** Комментарии не переводятся: русские пояснения в них уместны. */
function stripComments(source: string): string {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .split("\n")
    .filter((line) => !line.trim().startsWith("//"))
    .join("\n");
}

describe("локализация", () => {
  it("в исходниках вне словаря нет русских строк", () => {
    const offenders = Object.entries(SOURCES)
      // `./*.ts` — сам каталог словаря: русские значения там и должны быть.
      .filter(
        ([path]) =>
          !path.startsWith("./") &&
          !path.includes("/i18n/") &&
          !path.endsWith(".test.ts"),
      )
      .filter(([, source]) => CYRILLIC.test(stripComments(source)))
      .map(([path]) => path);

    expect(offenders).toEqual([]);
  });

  it("на каждый ключ есть все три языка", () => {
    for (const key of Object.keys(az)) {
      // Пустое значение — осознанное решение (например, убранный подзаголовок),
      // поэтому проверяется наличие ключа, а не его непустота.
      expect(key in ru, `ru: ${key}`).toBe(true);
      expect(key in en, `en: ${key}`).toBe(true);
    }
  });
});
