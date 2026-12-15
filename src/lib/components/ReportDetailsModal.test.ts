import { render, screen, fireEvent, cleanup } from "@testing-library/svelte";
import { describe, it, expect, vi, afterEach } from "vitest";

import ReportDetailsModal from "./ReportDetailsModal.svelte";

const columns = [
  { key: "name", label: "Лекарство" },
  { key: "quantity", label: "Шт.", numeric: true },
  { key: "visits", label: "Визитов", numeric: true },
];

const rows = [
  { name: "Анальгин", quantity: 7, visits: 2 },
  { name: "Аспирин", quantity: 1, visits: 1 },
];

function renderModal(overrides: Partial<{ rows: typeof rows }> = {}) {
  const onClose = vi.fn();
  render(ReportDetailsModal, {
    props: {
      title: "Расход препаратов",
      subtitle: "Период: последние 30 дней",
      columns,
      rows: overrides.rows ?? rows,
      onClose,
    },
  });
  return { onClose };
}

/** В окне две кнопки с именем «Закрыть»: крестик в шапке и кнопка в подвале. */
function closeButtons(): HTMLElement[] {
  return screen.getAllByRole("button", { name: "Закрыть" });
}

afterEach(() => cleanup());

describe("ReportDetailsModal", () => {
  it("показывает все строки и итоговую сумму", () => {
    renderModal();

    expect(screen.getByText("Анальгин")).toBeTruthy();
    expect(screen.getByText("Аспирин")).toBeTruthy();
    expect(screen.getByText("Итого")).toBeTruthy();
    // 7 + 1 штук и 2 + 1 визитов
    expect(screen.getByText("8")).toBeTruthy();
    expect(screen.getByText("3")).toBeTruthy();
  });

  it("закрывается по кнопке", async () => {
    const { onClose } = renderModal();

    await fireEvent.click(screen.getAllByRole("button", { name: "Закрыть" })[0]);

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("переводит фокус в окно при открытии", () => {
    renderModal();

    const dialog = screen.getByRole("dialog");
    expect(dialog.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).toBe(closeButtons()[0]);
  });

  it("не выпускает фокус из окна переходом по Tab", async () => {
    renderModal();
    const buttons = closeButtons();
    const first = buttons[0];
    const last = buttons[buttons.length - 1];

    // Последний элемент → первый.
    last.focus();
    await fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(first);

    // Первый элемент → последний по Shift+Tab.
    first.focus();
    await fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(last);
  });

  it("закрывается клавишей Escape", async () => {
    const { onClose } = renderModal();

    await fireEvent.keyDown(window, { key: "Escape" });

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("закрывается кликом по фону, но не по содержимому", async () => {
    const { onClose } = renderModal();

    await fireEvent.click(screen.getByRole("dialog"));
    expect(onClose).not.toHaveBeenCalled();

    const overlay = screen.getByRole("presentation");
    await fireEvent.click(overlay);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
