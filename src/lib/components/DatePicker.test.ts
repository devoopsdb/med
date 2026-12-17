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
    expect(dialog.style.position).toBe("fixed");
    // Месяц и дни недели приходят из словаря на языке интерфейса.
    expect(/[А-Яа-яЁё]/.test(dialog.textContent ?? "")).toBe(true);
    expect(
      (screen.getByRole("combobox", { name: "Месяц" }) as HTMLSelectElement).value,
    ).toBe("2");
    expect(
      (screen.getByRole("combobox", { name: "Год" }) as HTMLSelectElement).value,
    ).toBe("2026");
  });

  it("переключает месяц стрелками", async () => {
    const onSelect = mount();
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));
    await fireEvent.click(screen.getByRole("button", { name: "Предыдущий месяц" }));

    expect(
      (screen.getByRole("combobox", { name: "Месяц" }) as HTMLSelectElement).value,
    ).toBe("1");
    await fireEvent.click(screen.getByRole("button", { name: "15" }));
    expect(onSelect).toHaveBeenCalledWith("2026-02-15");
  });

  it("позволяет перейти на прошлый год отдельным выбором", async () => {
    const onSelect = mount("2026-12-14");
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));

    const year = screen.getByRole("combobox", { name: "Год" }) as HTMLSelectElement;
    await fireEvent.change(year, { target: { value: "2025" } });

    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(year.value).toBe("2025");
    await fireEvent.click(screen.getByRole("button", { name: "15" }));
    expect(onSelect).toHaveBeenCalledWith("2025-12-15");
  });

  it("позволяет выбрать месяц напрямую", async () => {
    const onSelect = mount("2026-03-10");
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));

    const month = screen.getByRole("combobox", { name: "Месяц" }) as HTMLSelectElement;
    await fireEvent.change(month, { target: { value: "1" } });

    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(month.value).toBe("1");
    await fireEvent.click(screen.getByRole("button", { name: "15" }));
    expect(onSelect).toHaveBeenCalledWith("2026-02-15");
  });

  it("стрелка в январе открывает декабрь предыдущего года", async () => {
    const onSelect = mount("2026-01-10");
    await fireEvent.click(screen.getByRole("button", { name: "Выберите дату" }));
    await fireEvent.click(screen.getByRole("button", { name: "Предыдущий месяц" }));
    await fireEvent.click(screen.getByRole("button", { name: "15" }));

    expect(onSelect).toHaveBeenCalledWith("2025-12-15");
  });

  it("показывает азербайджанские названия месяцев в списке выбора", async () => {
    setLocale("az");
    mount("2026-12-14");
    await fireEvent.click(screen.getByRole("button", { name: "Tarix seçin" }));

    const month = screen.getByRole("combobox", { name: "Ay" }) as HTMLSelectElement;
    const labels = Array.from(month.options).map((option) =>
      (option.textContent ?? "").toLowerCase(),
    );
    expect(labels).toContain("yanvar");
    expect(labels).toContain("dekabr");
    expect(labels).not.toContain("january");
    expect(labels).not.toContain("december");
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
    expect(screen.getByRole("combobox", { name: "Month" })).toBeTruthy();
    expect(screen.getByRole("combobox", { name: "Year" })).toBeTruthy();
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
    const month = screen.getByRole("combobox", { name: "Ay" }) as HTMLSelectElement;
    expect(month.selectedOptions[0].textContent).toBe("Dekabr");
    const year = screen.getByRole("combobox", { name: "İl" }) as HTMLSelectElement;
    expect(year.value).toBe("2026");
    expect(text).not.toMatch(/Mon|Tue|Wed|December|M12/);
  });
});
