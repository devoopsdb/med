import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import DatePicker from "./DatePicker.svelte";
import { setLocale } from "../i18n/index.svelte";
import { todayIso } from "../dates";

function mount(value = "2026-03-10", onSelect = vi.fn()) {
  render(DatePicker, { props: { value, ariaLabel: "Дата выдачи", onSelect } });
  return onSelect;
}

describe("DatePicker", () => {
  afterEach(cleanup);
  beforeEach(() => setLocale("ru"));

  it("показывает дату в формате ДД.ММ.ГГГГ", () => {
    mount();
    const input = screen.getByLabelText("Дата выдачи") as HTMLInputElement;
    expect(input.value).toBe("10.03.2026");
  });

  it("открывает календарь на языке интерфейса", async () => {
    mount();
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));

    const dialog = screen.getByRole("dialog");
    expect(dialog).toBeTruthy();
    // Месяц и дни недели приходят из Intl на языке интерфейса.
    expect(/[А-Яа-яЁё]/.test(dialog.textContent ?? "")).toBe(true);
    expect(screen.getByText(/2026/)).toBeTruthy();
  });

  it("переключает месяц стрелками", async () => {
    mount();
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));
    await fireEvent.click(screen.getByRole("button", { name: "Предыдущий месяц" }));

    expect(screen.getByText(/феврал/i)).toBeTruthy();
  });

  it("выбирает день и закрывает календарь", async () => {
    const onSelect = mount();
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));
    await fireEvent.click(screen.getByRole("button", { name: "15" }));

    expect(onSelect).toHaveBeenCalledWith("2026-03-15");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("не даёт выбрать будущий день", async () => {
    const today = todayIso();
    mount(today);
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));

    const day = Number(today.slice(8, 10));
    const lastDay = new Date(
      Number(today.slice(0, 4)),
      Number(today.slice(5, 7)),
      0,
    ).getDate();

    const todayButton = screen.getByRole("button", {
      name: String(day),
    }) as HTMLButtonElement;
    expect(todayButton.disabled).toBe(false);
    expect(todayButton.getAttribute("aria-pressed")).toBe("true");

    if (day < lastDay) {
      const future = screen.getByRole("button", {
        name: String(day + 1),
      }) as HTMLButtonElement;
      expect(future.disabled).toBe(true);
    }
  });

  it("переводит календарь при смене языка", async () => {
    setLocale("en");
    mount();
    await fireEvent.click(screen.getByRole("button", { name: "Pick a date" }));

    const dialog = screen.getByRole("dialog");
    expect(/[А-Яа-яЁё]/.test(dialog.textContent ?? "")).toBe(false);
    expect(/[A-Za-z]/.test(dialog.textContent ?? "")).toBe(true);
  });

  it("показывает дни недели и месяц по-азербайджански, а не по-английски", async () => {
    // В ICU-сборке WebView2 нет данных `az`: `Intl` молча отдавал root —
    // `Mon Tue ...` и `M12` вместо `B.e. Ç.a. ...` и `Dekabr`.
    setLocale("az");
    mount("2026-12-14");
    await fireEvent.click(screen.getByRole("button", { name: "Tarix seçin" }));

    const text = screen.getByRole("dialog").textContent ?? "";
    expect(text).toContain("B.e.");
    expect(text).toContain("Ç.a.");
    expect(text).toContain("Dekabr 2026");
    expect(text).not.toMatch(/Mon|Tue|Wed|December|M12/);
  });
});
