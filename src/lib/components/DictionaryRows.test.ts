import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { describe, it, expect, vi, afterEach } from "vitest";

import DictionaryRows from "./DictionaryRows.svelte";
import type { DictionaryRowView } from "../dictionaryRow";

const rows: DictionaryRowView[] = [
  { id: 1, name: "ОРВИ" },
  { id: 2, name: "Ангина" },
];

function renderRows(
  overrides: Partial<{
    rows: DictionaryRowView[];
    loading: boolean;
    emptyText: string;
    onSave: (id: number, name: string) => Promise<void>;
    onDelete: (row: DictionaryRowView) => void;
  }> = {},
) {
  const onSave = overrides.onSave ?? vi.fn(async () => {});
  const onDelete = overrides.onDelete ?? vi.fn();
  render(DictionaryRows, {
    props: {
      rows: overrides.rows ?? rows,
      nameLabel: "Значение",
      loading: overrides.loading ?? false,
      emptyText: overrides.emptyText ?? "Справочник пуст",
      emptyError: "Укажите значение справочника",
      onSave,
      onDelete,
    },
  });
  return { onSave, onDelete };
}

afterEach(() => cleanup());

describe("DictionaryRows", () => {
  it("выводит только название и действия, без счётчиков", () => {
    renderRows();

    expect(screen.getByText("ОРВИ")).toBeTruthy();
    expect(screen.getByText("Ангина")).toBeTruthy();
    // Название и колонка действий — больше ничего.
    expect(screen.getAllByRole("row")[1].querySelectorAll("td")).toHaveLength(2);
  });

  it("растягивает пустое состояние на всю ширину таблицы", () => {
    renderRows({ rows: [], emptyText: "Справочник пуст" });

    const cell = screen.getByText("Справочник пуст");
    // Название и колонка действий.
    expect(cell.getAttribute("colspan")).toBe("2");
  });

  it("показывает загрузку вместо пустого состояния", () => {
    renderRows({ rows: [], loading: true });

    expect(screen.getByText("Загрузка…")).toBeTruthy();
  });

  it("передаёт обрезанное имя в onSave и закрывает форму при успехе", async () => {
    const { onSave } = renderRows();

    await fireEvent.click(screen.getAllByRole("button", { name: "Переименовать" })[0]);
    await fireEvent.input(screen.getByLabelText("Значение"), { target: { value: "  ОРЗ  " } });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() => expect(onSave).toHaveBeenCalledWith(1, "ОРЗ"));
    await waitFor(() => expect(screen.queryByLabelText("Значение")).toBeNull());
  });

  it("оставляет форму открытой и показывает отказ бэкенда", async () => {
    const onSave = vi.fn().mockRejectedValue("Запись используется в журнале");
    renderRows({ onSave });

    await fireEvent.click(screen.getAllByRole("button", { name: "Переименовать" })[0]);
    await fireEvent.input(screen.getByLabelText("Значение"), { target: { value: "ОРЗ" } });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    expect(await screen.findByText("Запись используется в журнале")).toBeTruthy();
    expect(screen.getByLabelText("Значение")).toBeTruthy();
  });

  it("не отправляет пустое значение в onSave", async () => {
    const { onSave } = renderRows();

    await fireEvent.click(screen.getAllByRole("button", { name: "Переименовать" })[0]);
    await fireEvent.input(screen.getByLabelText("Значение"), { target: { value: "   " } });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    expect(await screen.findByText("Укажите значение справочника")).toBeTruthy();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("передаёт удаление в onDelete", async () => {
    const { onDelete } = renderRows();

    await fireEvent.click(screen.getAllByRole("button", { name: "Удалить" })[0]);

    expect(onDelete).toHaveBeenCalledWith(rows[0]);
  });

  it("возвращает список после отмены правки", async () => {
    renderRows();

    await fireEvent.click(screen.getAllByRole("button", { name: "Переименовать" })[0]);
    await fireEvent.click(screen.getByRole("button", { name: "Отмена" }));

    expect(screen.queryByLabelText("Значение")).toBeNull();
    expect(screen.getByText("ОРВИ")).toBeTruthy();
  });
});
