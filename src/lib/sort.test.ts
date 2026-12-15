import { describe, it, expect } from "vitest";
import { azCompare, gradeCompare } from "./sort";

function sorted(values: string[], compare: (a: string, b: string) => number): string[] {
  return [...values].sort(compare);
}

describe("azCompare", () => {
  it("ставит буквы азербайджанского алфавита на их место, а не по коду символа", () => {
    // По коду символа `Ş` (U+015E) идёт после `Z` (U+005A).
    expect(sorted(["Zaur", "Şərəf"], azCompare)).toEqual(["Şərəf", "Zaur"]);
    expect(azCompare("Şərəf", "Zaur")).toBeLessThan(0);
  });

  it("не зависит от регистра", () => {
    expect(sorted(["şamil", "Səbinə"], azCompare)).toEqual(["Səbinə", "şamil"]);
    expect(azCompare("İlqar", "ilqar")).toBe(0);
  });

  it("упорядочивает `ə`, `ç`, `ğ`, `ö`, `ü`, `ı` внутри алфавита", () => {
    const values = ["zeytun", "əli", "çinar", "ğəncə", "öncə", "üzüm", "ılqar", "banan", "alma"];
    expect(sorted(values, azCompare)).toEqual([
      "alma",
      "banan",
      "çinar",
      "əli",
      "ğəncə",
      "ılqar",
      "öncə",
      "üzüm",
      "zeytun",
    ]);
  });

  it("ставит кириллицу после азербайджанских букв по коду символа", () => {
    // Кириллица не входит в алфавит: ранг 2, выше ранга 1 у `z`.
    expect(sorted(["Иванов", "Zaur"], azCompare)).toEqual(["Zaur", "Иванов"]);
    expect(sorted(["Пётр", "Иван"], azCompare)).toEqual(["Иван", "Пётр"]);
  });
});

describe("gradeCompare", () => {
  it("сравнивает классы по числу, а не строкой", () => {
    expect(sorted(["10А", "8А"], gradeCompare)).toEqual(["8А", "10А"]);
    expect(azCompare("10А", "8А")).toBeLessThan(0);
  });

  it("сравнивает остаток после числа как букву", () => {
    expect(sorted(["6Б", "6А", "7А"], gradeCompare)).toEqual(["6А", "6Б", "7А"]);
  });

  it("выносит значения без числа в конец", () => {
    expect(sorted(["Прочие", "8А", "10Б"], gradeCompare)).toEqual(["8А", "10Б", "Прочие"]);
    expect(sorted(["Прочие", "Не указан", "1А"], gradeCompare)).toEqual(["1А", "Не указан", "Прочие"]);
  });

  it("выносит в конец остаток длиннее одной буквы", () => {
    // `grade_key` считает распознанным только число и не более одной буквы.
    expect(sorted(["7АБ", "7А"], gradeCompare)).toEqual(["7А", "7АБ"]);
  });
});
