import { beforeEach, describe, expect, it } from "vitest";
import { az } from "./az";
import { ru } from "./ru";
import { en } from "./en";
import {
  formatAge,
  formatNumber,
  formatTemperature,
  getLocale,
  plural,
  setLocale,
  t,
} from "./index.svelte";

const forms = { one: "{count} визит", few: "{count} визита", many: "{count} визитов" };

describe("i18n", () => {
  // Общий сетап тестов фиксирует русский, поэтому язык выставляется явно.
  beforeEach(() => setLocale("az"));

  it("азербайджанский словарь — эталон и переводит подписи", () => {
    expect(getLocale()).toBe("az");
    expect(t("nav.dispensing")).toBe("Qeydiyyat");
  });

  it("переключает язык и переводит подписи", () => {
    setLocale("en");
    expect(t("nav.dispensing")).toBe("Dispensing");
    setLocale("ru");
    expect(t("nav.dispensing")).toBe("Выдача");
    setLocale("az");
  });

  it("подставляет параметры", () => {
    setLocale("ru");
    expect(t("journal.total", { count: 5 })).toBe("Всего записей: 5");
    setLocale("az");
    expect(t("export.saved", { path: "/tmp/a.xlsx" })).toBe(
      "Fayl yadda saxlanıldı: /tmp/a.xlsx",
    );
  });

  it("оставляет неизвестную подстановку видимой", () => {
    setLocale("ru");
    expect(t("journal.total", { other: 1 })).toBe("Всего записей: {count}");
    setLocale("az");
  });

  it("выбирает форму числа по правилам языка", () => {
    setLocale("ru");
    expect(plural(1, forms)).toBe("1 визит");
    expect(plural(3, forms)).toBe("3 визита");
    expect(plural(5, forms)).toBe("5 визитов");
    expect(plural(11, forms)).toBe("11 визитов");
    expect(plural(21, forms)).toBe("21 визит");

    setLocale("en");
    expect(plural(1, forms)).toBe("1 визит");
    expect(plural(2, forms)).toBe("2 визитов");

    setLocale("az");
    expect(plural(5, forms)).toBe("5 визитов");
  });

  it("форматирует числа и температуру по языку", () => {
    setLocale("en");
    expect(formatNumber(1234)).toBe("1,234");
    expect(formatTemperature(36.6)).toBe("36.6");

    setLocale("ru");
    expect(formatNumber(1234).replace(/\u00a0/g, " ")).toBe("1 234");
    expect(formatTemperature(36.6)).toBe("36,6");

    setLocale("az");
    expect(formatTemperature(36.6)).toBe("36,6");
  });

  it("склоняет возраст по-русски", () => {
    setLocale("ru");
    expect(formatAge("2025-05-10", new Date(2026, 4, 10))).toBe("1 год");
    expect(formatAge("2024-05-10", new Date(2026, 4, 10))).toBe("2 года");
    expect(formatAge("2021-05-10", new Date(2026, 4, 10))).toBe("5 лет");
    expect(formatAge("2015-05-10", new Date(2026, 4, 10))).toBe("11 лет");
    expect(formatAge("2005-05-10", new Date(2026, 4, 10))).toBe("21 год");
  });

  it("склоняет возраст по-английски и по-азербайджански", () => {
    setLocale("en");
    expect(formatAge("2025-05-10", new Date(2026, 4, 10))).toBe("1 year");
    expect(formatAge("2021-05-10", new Date(2026, 4, 10))).toBe("5 years");

    setLocale("az");
    expect(formatAge("2025-05-10", new Date(2026, 4, 10))).toBe("1 yaş");
    expect(formatAge("2021-05-10", new Date(2026, 4, 10))).toBe("5 yaş");
  });

  it("считает полные годы с учётом дня рождения и 29 февраля", () => {
    setLocale("ru");
    expect(formatAge("2020-05-10", new Date(2026, 4, 9))).toBe("5 лет");
    expect(formatAge("2020-05-10", new Date(2026, 4, 10))).toBe("6 лет");
    expect(formatAge("2020-02-29", new Date(2024, 1, 29))).toBe("4 года");
    expect(formatAge("2020-02-29", new Date(2025, 1, 28))).toBe("4 года");
    expect(formatAge("2020-02-29", new Date(2025, 2, 1))).toBe("5 лет");
  });

  it("не выводит возраст без даты рождения", () => {
    setLocale("ru");
    expect(formatAge(null, new Date(2026, 4, 10))).toBe("");
    expect(formatAge("", new Date(2026, 4, 10))).toBe("");
  });

  it("все три словаря содержат полный набор ключей", () => {
    const reference = Object.keys(az).sort();
    expect(Object.keys(ru).sort()).toEqual(reference);
    expect(Object.keys(en).sort()).toEqual(reference);
  });
});
