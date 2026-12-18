import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const api = vi.hoisted(() => ({ listDispensings: vi.fn() }));

vi.mock("../api", () => api);

import StudentVisitHistoryModal from "./StudentVisitHistoryModal.svelte";
import type { DispensingRecord } from "../api";

function visit(id: number, issuedAt: string, overrides: Partial<DispensingRecord> = {}): DispensingRecord {
  return {
    id,
    student_id: 1,
    full_name: "Иван Иванов",
    issued_at: issuedAt,
    medications: [{ medication_id: 1, name: "Анальгин", quantity: 2 }],
    total_quantity: 2,
    diagnosis_name: "ОРВИ",
    note_name: "Покой",
    grade_name: "7А",
    temperature: null,
    sent_home: false,
    first_aid: ["Холод"],
    created_at: issuedAt,
    updated_at: issuedAt,
    ...overrides,
  };
}

function renderModal() {
  const onClose = vi.fn();
  const onToast = vi.fn();
  const { container } = render(StudentVisitHistoryModal, {
    props: { studentId: 1, studentName: "Иван Иванов", onClose, onToast },
  });
  return { onClose, onToast, container };
}

afterEach(() => cleanup());

beforeEach(() => {
  api.listDispensings.mockReset();
  api.listDispensings.mockResolvedValue({
    items: [
      visit(3, "2026-12-12T10:00:00", { sent_home: true }),
      visit(2, "2026-12-11T10:00:00"),
      visit(1, "2026-12-10T10:00:00"),
    ],
    total: 5,
  });
});

describe("StudentVisitHistoryModal", () => {
  it("показывает короткий список последних визитов", async () => {
    renderModal();

    expect(await screen.findByRole("dialog")).toBeTruthy();
    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenCalledWith({
        student_id: 1,
        limit: 3,
        offset: 0,
      }),
    );
    expect(screen.getByRole("heading", { name: "Визиты" })).toBeTruthy();
    expect(screen.getByText("Иван Иванов")).toBeTruthy();
    expect(await screen.findByText("Всего визитов: 5")).toBeTruthy();
    for (const header of [
      "Дата и время",
      "Лекарства",
      "Первая помощь",
      "Диагноз",
      "Примечание",
      "Домой",
    ]) {
      expect(screen.getByRole("columnheader", { name: header })).toBeTruthy();
    }
    expect(screen.getAllByRole("row")).toHaveLength(4);
    expect(screen.getByText("12.12.2026 10:00")).toBeTruthy();
    expect(screen.getAllByText("Анальгин × 2")).toHaveLength(3);
    expect(screen.getAllByText("Холод")).toHaveLength(3);
    expect(screen.getAllByText("ОРВИ")).toHaveLength(3);
    expect(screen.getAllByText("Покой")).toHaveLength(3);
    expect(screen.getByRole("img", { name: "Домой" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Вся история визитов" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Показать ещё" })).toBeNull();
  });

  it("не показывает кнопку полной истории, если визитов не больше трёх", async () => {
    api.listDispensings.mockResolvedValue({
      items: [visit(2, "2026-12-11T10:00:00"), visit(1, "2026-12-10T10:00:00")],
      total: 2,
    });
    renderModal();
    await screen.findByText("11.12.2026 10:00");

    expect(screen.queryByRole("button", { name: "Вся история визитов" })).toBeNull();
  });

  it("раскрывает полную историю визитов по кнопке", async () => {
    api.listDispensings
      .mockResolvedValueOnce({
        items: [
          visit(3, "2026-12-12T10:00:00"),
          visit(2, "2026-12-11T10:00:00"),
          visit(1, "2026-12-10T10:00:00"),
        ],
        total: 5,
      })
      .mockResolvedValueOnce({
        items: [
          visit(5, "2026-12-14T10:00:00"),
          visit(4, "2026-12-13T10:00:00"),
          visit(3, "2026-12-12T10:00:00"),
          visit(2, "2026-12-11T10:00:00"),
          visit(1, "2026-12-10T10:00:00"),
        ],
        total: 5,
      });
    renderModal();
    await screen.findByText("12.12.2026 10:00");

    await fireEvent.click(screen.getByRole("button", { name: "Вся история визитов" }));

    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenLastCalledWith({
        student_id: 1,
        limit: 50,
        offset: 0,
      }),
    );
    expect(await screen.findByRole("heading", { name: "История визитов" })).toBeTruthy();
    expect(await screen.findByText("14.12.2026 10:00")).toBeTruthy();
    expect(screen.getAllByRole("row")).toHaveLength(6);
    expect(screen.queryByRole("button", { name: "Вся история визитов" })).toBeNull();
  });

  it("догружает следующую порцию в полной истории", async () => {
    const makeVisits = (from: number, count: number) =>
      Array.from({ length: count }, (_, index) =>
        visit(from - index, "2026-12-10T10:00:00"),
      );
    api.listDispensings
      .mockResolvedValueOnce({ items: makeVisits(55, 3), total: 55 })
      .mockResolvedValueOnce({ items: makeVisits(55, 50), total: 55 })
      .mockResolvedValueOnce({ items: makeVisits(5, 5), total: 55 });
    renderModal();
    await screen.findByText("Всего визитов: 55");

    await fireEvent.click(screen.getByRole("button", { name: "Вся история визитов" }));
    expect(await screen.findByRole("button", { name: "Показать ещё" })).toBeTruthy();
    expect(screen.getAllByRole("row")).toHaveLength(51);

    await fireEvent.click(screen.getByRole("button", { name: "Показать ещё" }));

    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenLastCalledWith({
        student_id: 1,
        limit: 50,
        offset: 50,
      }),
    );
    await waitFor(() => expect(screen.getAllByRole("row")).toHaveLength(56));
    expect(screen.queryByRole("button", { name: "Показать ещё" })).toBeNull();
  });

  it("закрывается по Escape", async () => {
    const { onClose } = renderModal();
    await screen.findByRole("dialog");

    await fireEvent.keyDown(window, { key: "Escape" });

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("закрывается кнопкой закрытия", async () => {
    const { onClose } = renderModal();
    await screen.findByRole("dialog");

    await fireEvent.click(screen.getByRole("button", { name: "Закрыть" }));

    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("закрывается кликом по фону, но не по содержимому", async () => {
    const { onClose, container } = renderModal();
    const dialog = await screen.findByRole("dialog");
    const overlay = container.querySelector(".overlay") as HTMLElement;

    await fireEvent.click(dialog);
    expect(onClose).not.toHaveBeenCalled();

    await fireEvent.click(overlay);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("не показывает кнопки редактирования и удаления визитов", async () => {
    renderModal();
    await screen.findByRole("dialog");
    await screen.findByText("12.12.2026 10:00");

    expect(screen.queryByRole("button", { name: /Редактировать|Удалить/ })).toBeNull();
    expect(screen.queryByRole("columnheader", { name: /Действия/i })).toBeNull();
  });
});
