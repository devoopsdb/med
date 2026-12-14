import { describe, expect, it } from "vitest";
import {
  formatTimeHm,
  maskTimeDigits as mask,
  parseTimeHm,
} from "./dates";

describe("formatTimeHm", () => {
  it("добивает часы и минуты до двух цифр", () => {
    expect(formatTimeHm(9, 5)).toBe("09:05");
    expect(formatTimeHm(23, 59)).toBe("23:59");
  });
});

describe("maskTimeDigits", () => {
  it("раскладывает четыре цифры как ЧЧ:ММ", () => {
    // Сценарий спеки: ввод `1035` даёт `10:35`.
    expect(mask("1035")).toBe("10:35");
  });

  it("сдвигает недопустимую пару в трёхзначном вводе", () => {
    // Сценарий спеки: ввод `905` даёт `09:05`.
    expect(mask("905")).toBe("09:05");
    expect(mask("103")).toBe("10:3");
  });

  it("читает недопустимую пару как час и минуту", () => {
    // Минуты не добиваются нулём посреди набора, иначе ввод `05:55` невозможен.
    expect(mask("55")).toBe("05:5");
    expect(mask("055")).toBe("05:5");
    expect(mask("0555")).toBe("05:55");
  });

  it("не исправляет недопустимый четырёхзначный ввод", () => {
    // Четыре цифры однозначны: `2460` обязан остаться ошибкой ввода.
    expect(mask("2460")).toBe("24:60");
  });

  it("отбрасывает нецифровые символы и лишние цифры", () => {
    expect(mask("10:35")).toBe("10:35");
    expect(mask("1a0b3c5")).toBe("10:35");
    expect(mask("103599")).toBe("10:35");
  });

  it("отдаёт частичный ввод как есть", () => {
    expect(mask("")).toBe("");
    expect(mask("1")).toBe("1");
    expect(mask("10")).toBe("10");
  });
});

describe("parseTimeHm", () => {
  it("нормализует ручной ввод ведущими нулями", () => {
    expect(parseTimeHm("9:5")).toBe("09:05");
    expect(parseTimeHm(" 10:35 ")).toBe("10:35");
    expect(parseTimeHm("0:00")).toBe("00:00");
  });

  it("отказывает недопустимому времени", () => {
    expect(parseTimeHm("24:60")).toBeNull();
    expect(parseTimeHm("24:00")).toBeNull();
    expect(parseTimeHm("23:60")).toBeNull();
  });

  it("отказывает строке без разделителя и нецифровому вводу", () => {
    expect(parseTimeHm("2460")).toBeNull();
    expect(parseTimeHm("ab:cd")).toBeNull();
    expect(parseTimeHm("")).toBeNull();
  });
});
