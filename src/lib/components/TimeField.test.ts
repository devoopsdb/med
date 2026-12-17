import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import TimeField from "./TimeField.svelte";
import { setLocale, t } from "../i18n/index.svelte";

function mount(value = "11:05", onSelect = vi.fn()) {
  render(TimeField, { props: { value, ariaLabel: "Время выдачи", onSelect } });
  return onSelect;
}

async function openPicker() {
  await fireEvent.click(screen.getByRole("button", { name: t("time.pick") }));
  return screen.getByRole("dialog");
}

describe("TimeField", () => {
  afterEach(cleanup);
  beforeEach(() => setLocale("ru"));

  it("показывает время в 24-часовом виде без AM/PM", () => {
    mount();
    const input = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    expect(input.value).toBe("11:05");
    expect(input.value).not.toMatch(/AM|PM/);
  });

  it("открывает списки часов и минут на языке интерфейса", async () => {
    mount();
    const dialog = await openPicker();

    expect(dialog.style.position).toBe("fixed");
    const hours = screen.getByRole("list", { name: "Часы" });
    const minutes = screen.getByRole("list", { name: "Минуты" });
    expect(within(hours).getAllByRole("button")).toHaveLength(24);
    expect(within(minutes).getAllByRole("button")).toHaveLength(60);
    expect(within(hours).getByRole("button", { name: "23" })).toBeTruthy();
  });

  it("не показывает AM/PM ни на одном языке", async () => {
    for (const locale of ["ru", "az", "en"] as const) {
      setLocale(locale);
      mount();
      const dialog = await openPicker();
      expect(dialog.textContent ?? "").not.toMatch(/AM|PM/);
      cleanup();
    }
  });

  it("выбор часа сохраняет минуты и оставляет список открытым", async () => {
    const onSelect = mount("11:25");
    await openPicker();

    const hours = screen.getByRole("list", { name: "Часы" });
    await fireEvent.click(within(hours).getByRole("button", { name: "09" }));

    expect(onSelect).toHaveBeenLastCalledWith("09:25");
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("выбор минут применяется к текущему часу и закрывает список", async () => {
    const onSelect = mount("09:00");
    await openPicker();

    const minutes = screen.getByRole("list", { name: "Минуты" });
    await fireEvent.click(within(minutes).getByRole("button", { name: "05" }));

    expect(onSelect).toHaveBeenLastCalledWith("09:05");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("закрывает список по Escape", async () => {
    mount();
    await openPicker();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("маскирует четырёхзначный набор", async () => {
    const onSelect = mount("11:05");
    const input = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "1035" } });

    expect(input.value).toBe("10:35");
    expect(onSelect).toHaveBeenLastCalledWith("10:35");
  });

  it("маскирует трёхзначный набор сдвигом", async () => {
    const onSelect = mount("11:05");
    const input = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "905" } });

    expect(input.value).toBe("09:05");
    expect(onSelect).toHaveBeenLastCalledWith("09:05");
  });

  it("добивает ведущие нули на blur", async () => {
    const onSelect = mount("11:05");
    const input = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "9:5" } });
    expect(input.value).toBe("09:5");

    await fireEvent.blur(input);
    expect(input.value).toBe("09:05");
    expect(onSelect).toHaveBeenLastCalledWith("09:05");
  });

  it("не подменяет незавершённый набор", async () => {
    const onSelect = mount("11:05");
    const input = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "10" } });

    expect(onSelect).not.toHaveBeenCalled();
  });

  it("пропускает недопустимое время до валидации формы", async () => {
    const onSelect = mount("11:05");
    const input = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    await fireEvent.input(input, { target: { value: "2460" } });
    await fireEvent.blur(input);

    // Правило проверяет `combineDateTime`, поэтому значение уходит как введено.
    expect(input.value).toBe("24:60");
    expect(onSelect).toHaveBeenLastCalledWith("24:60");
  });

  it("передаёт invalid в разметку поля", () => {
    render(TimeField, {
      props: { value: "11:05", invalid: true, ariaLabel: "Время выдачи", onSelect: vi.fn() },
    });
    const input = screen.getByLabelText("Время выдачи");
    expect(input.getAttribute("aria-invalid")).toBe("true");
  });
});
