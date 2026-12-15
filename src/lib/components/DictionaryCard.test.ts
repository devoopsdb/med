import { render, screen, cleanup, fireEvent, waitFor, within } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const { listDictionary, renameDictionaryEntry, deleteDictionaryEntry } = vi.hoisted(() => ({
  listDictionary: vi.fn(),
  renameDictionaryEntry: vi.fn(),
  deleteDictionaryEntry: vi.fn(),
}));

vi.mock("../api", () => ({ listDictionary, renameDictionaryEntry, deleteDictionaryEntry }));

import DictionaryCard from "./DictionaryCard.svelte";
import type { DictionaryRow } from "../api";

function row(id: number, name: string, usage = 0): DictionaryRow {
  return { id, name, usage_count: usage, created_at: "2026-01-01T00:00:00" };
}

const seven = [
  row(1, "ОРВИ", 12),
  row(2, "Ангина", 9),
  row(3, "Грипп", 7),
  row(4, "Бронхит", 5),
  row(5, "Отит", 3),
  row(6, "Гастрит", 2),
  row(7, "Рахит", 1),
];

const three = [row(1, "ОРВИ", 12), row(2, "Ангина", 9), row(3, "Грипп", 7)];

function renderCard(rows: DictionaryRow[]) {
  listDictionary.mockResolvedValue(rows);
  const onToast = vi.fn();
  render(DictionaryCard, {
    props: {
      kind: "diagnosis",
      title: "Диагнозы",
      hint: "Пополняется при сохранении выдачи с новым диагнозом.",
      emptyText: "Справочник диагнозов пока пуст",
      visible: true,
      onToast,
    },
  });
  return { onToast };
}

/** Названия строк таблицы в порядке отрисовки, без шапки. */
function visibleNames(root: HTMLElement): string[] {
  return within(root)
    .getAllByRole("row")
    .slice(1)
    .map((line) => line.querySelector("td")?.textContent?.trim() ?? "");
}

afterEach(() => cleanup());

beforeEach(() => {
  listDictionary.mockReset();
  renameDictionaryEntry.mockReset();
  deleteDictionaryEntry.mockReset();
  renameDictionaryEntry.mockResolvedValue(row(1, "ОРЗ", 12));
  deleteDictionaryEntry.mockResolvedValue(undefined);
});

describe("DictionaryCard", () => {
  it("показывает первые пять записей из семи и кнопку «Показать все»", async () => {
    renderCard(seven);

    expect(await screen.findByText("ОРВИ")).toBeTruthy();
    const table = screen.getByRole("table");
    expect(visibleNames(table)).toEqual(["ОРВИ", "Ангина", "Грипп", "Бронхит", "Отит"]);
    expect(screen.getByRole("button", { name: "Показать все" })).toBeTruthy();
    expect(screen.getByText("Всего в справочнике: 7")).toBeTruthy();
  });

  it("не показывает кнопку, когда записей не больше пяти", async () => {
    renderCard(three);

    expect(await screen.findByText("ОРВИ")).toBeTruthy();
    expect(visibleNames(screen.getByRole("table"))).toEqual(["ОРВИ", "Ангина", "Грипп"]);
    expect(screen.queryByRole("button", { name: "Показать все" })).toBeNull();
  });

  it("показывает пустое состояние, когда справочник пуст", async () => {
    renderCard([]);

    expect(await screen.findByText("Справочник диагнозов пока пуст")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Показать все" })).toBeNull();
  });

  it("открывает окно со всеми записями по кнопке", async () => {
    renderCard(seven);

    await fireEvent.click(await screen.findByRole("button", { name: "Показать все" }));

    const dialog = screen.getByRole("dialog");
    expect(visibleNames(dialog)).toEqual([
      "ОРВИ",
      "Ангина",
      "Грипп",
      "Бронхит",
      "Отит",
      "Гастрит",
      "Рахит",
    ]);
  });

  it("переносит переименование из окна в превью", async () => {
    const { onToast } = renderCard(seven);
    await fireEvent.click(await screen.findByRole("button", { name: "Показать все" }));
    const dialog = screen.getByRole("dialog");

    listDictionary.mockResolvedValue([row(1, "ОРЗ", 12), ...seven.slice(1)]);
    await fireEvent.click(within(dialog).getAllByRole("button", { name: "Переименовать" })[0]);
    await fireEvent.input(within(dialog).getByLabelText("Значение"), {
      target: { value: "ОРЗ" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Сохранить" }));

    await waitFor(() => expect(renameDictionaryEntry).toHaveBeenCalledWith("diagnosis", 1, "ОРЗ"));
    expect(await screen.findByText("ОРЗ")).toBeTruthy();
    expect(onToast).toHaveBeenCalledWith("Справочник обновлён", "success");
  });

  it("не закрывает окно по Escape, пока открыто подтверждение удаления", async () => {
    renderCard(seven);
    await fireEvent.click(await screen.findByRole("button", { name: "Показать все" }));
    const dialog = screen.getByRole("dialog");

    await fireEvent.click(within(dialog).getAllByRole("button", { name: "Удалить" })[0]);
    expect(screen.getByText("Удалить значение?")).toBeTruthy();
    expect(screen.getAllByRole("dialog")).toHaveLength(2);

    await fireEvent.keyDown(window, { key: "Escape" });

    // Окно списка и подтверждение остаются: Esc закрывает только нижний слой.
    expect(screen.getAllByRole("dialog")).toHaveLength(2);
    expect(screen.getByText("Удалить значение?")).toBeTruthy();
  });

  it("закрывает окно обычным Escape", async () => {
    renderCard(seven);
    await fireEvent.click(await screen.findByRole("button", { name: "Показать все" }));
    expect(screen.getByRole("dialog")).toBeTruthy();

    await fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
});
