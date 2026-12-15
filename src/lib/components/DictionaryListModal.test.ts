import { render, screen, cleanup, fireEvent } from "@testing-library/svelte";
import { describe, it, expect, vi, afterEach } from "vitest";

import DictionaryListModal from "./DictionaryListModal.svelte";
import type { DictionaryRowView } from "../dictionaryRow";

const grades: DictionaryRowView[] = [
  { id: 1, name: "7А" },
  { id: 2, name: "7Б" },
  { id: 3, name: "8А" },
  { id: 4, name: "10А" },
];

function renderModal(
  overrides: Partial<{
    rows: DictionaryRowView[];
    closeOnEscape: boolean;
  }> = {},
) {
  const onClose = vi.fn();
  const onSave = vi.fn(async () => {});
  const onDelete = vi.fn();
  const { container } = render(DictionaryListModal, {
    props: {
      kind: "grade",
      title: "Классы",
      rows: overrides.rows ?? grades,
      nameLabel: "Значение",
      loading: false,
      emptyText: "Справочник классов пока пуст",
      emptyError: "Укажите значение справочника",
      closeOnEscape: overrides.closeOnEscape ?? true,
      onSave,
      onDelete,
      onClose,
    },
  });
  return { onClose, onSave, onDelete, container };
}

/** Названия строк тела таблицы в порядке отрисовки, без шапки. */
function visibleNames(): string[] {
  return screen
    .getAllByRole("row")
    .slice(1)
    .map((row) => row.querySelector("td")?.textContent?.trim() ?? "");
}

function searchBox(): HTMLInputElement {
  return screen.getByLabelText("Поиск по справочнику") as HTMLInputElement;
}

afterEach(() => cleanup());

describe("DictionaryListModal", () => {
  it("выводит полный список и отдельный id заголовка", () => {
    const { container } = renderModal();

    expect(screen.getByText("Классы")).toBeTruthy();
    expect(screen.getByText("Всего в справочнике: 4")).toBeTruthy();
    expect(visibleNames()).toEqual(["7А", "7Б", "8А", "10А"]);
    // Заголовок окна не должен совпадать с id заголовка карточки в превью.
    expect(container.querySelector("#grade-modal-title")).toBeTruthy();
    expect(container.querySelector("#grade-title")).toBeNull();
  });

  it("фильтрует список по вводу и сохраняет порядок", async () => {
    renderModal();

    await fireEvent.input(searchBox(), { target: { value: "7" } });
    expect(visibleNames()).toEqual(["7А", "7Б"]);

    await fireEvent.input(searchBox(), { target: { value: "А" } });
    // Порядок прежний, а не по коду символа: иначе «10А» ушёл бы вперёд «7А».
    expect(visibleNames()).toEqual(["7А", "8А", "10А"]);
  });

  it("находит запись по азербайджанской i-графеме в любом регистре", async () => {
    renderModal({
      rows: [
        { id: 1, name: "İnci Quliyeva" },
        { id: 2, name: "Rəşad Məmmədov" },
      ],
    });

    await fireEvent.input(searchBox(), { target: { value: "inci" } });
    expect(visibleNames()).toEqual(["İnci Quliyeva"]);

    await fireEvent.input(searchBox(), { target: { value: "İNCİ" } });
    expect(visibleNames()).toEqual(["İnci Quliyeva"]);
  });

  it("показывает сообщение, когда поиск ничего не нашёл", async () => {
    renderModal();

    await fireEvent.input(searchBox(), { target: { value: "нет такого" } });

    expect(screen.getByText("Ничего не найдено")).toBeTruthy();
    expect(screen.queryByText("Справочник классов пока пуст")).toBeNull();
  });

  it("возвращает полный список после очистки поиска", async () => {
    renderModal();

    await fireEvent.input(searchBox(), { target: { value: "7" } });
    expect(visibleNames()).toEqual(["7А", "7Б"]);

    await fireEvent.input(searchBox(), { target: { value: "" } });
    expect(visibleNames()).toEqual(["7А", "7Б", "8А", "10А"]);
  });

  it("ставит фокус в поле поиска при открытии", () => {
    renderModal();

    expect(document.activeElement).toBe(searchBox());
  });

  it("закрывается по кнопке, по Escape и по клику на подложку", async () => {
    const first = renderModal();
    await fireEvent.click(screen.getByRole("button", { name: "Закрыть" }));
    expect(first.onClose).toHaveBeenCalledTimes(1);
    cleanup();

    const second = renderModal();
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(second.onClose).toHaveBeenCalledTimes(1);
    cleanup();

    const third = renderModal();
    const overlay = third.container.querySelector(".overlay");
    expect(overlay).toBeTruthy();
    await fireEvent.click(overlay as HTMLElement);
    expect(third.onClose).toHaveBeenCalledTimes(1);
  });

  it("не закрывается по Escape, пока открыт диалог подтверждения", async () => {
    const { onClose } = renderModal({ closeOnEscape: false });

    await fireEvent.keyDown(window, { key: "Escape" });

    expect(onClose).not.toHaveBeenCalled();
  });
});
