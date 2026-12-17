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
      visit(2, "2026-12-12T10:00:00", { sent_home: true }),
      visit(1, "2026-12-10T10:00:00"),
    ],
    total: 2,
  });
});

describe("StudentVisitHistoryModal", () => {
  it("показывает таблицу всех визитов ученика", async () => {
    renderModal();

    const dialog = await screen.findByRole("dialog");
    expect(dialog).toBeTruthy();
    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenCalledWith({
        student_id: 1,
        limit: 50,
        offset: 0,
      }),
    );
    expect(screen.getByRole("heading", { name: "История визитов" })).toBeTruthy();
    expect(screen.getByText("Иван Иванов")).toBeTruthy();
    expect(await screen.findByText("Всего визитов: 2")).toBeTruthy();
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
    const rows = screen.getAllByRole("row");
    expect(rows).toHaveLength(3);
    expect(screen.getByText("12.12.2026 10:00")).toBeTruthy();
    expect(screen.getAllByText("Анальгин × 2")).toHaveLength(2);
    expect(screen.getAllByText("Холод")).toHaveLength(2);
    expect(screen.getAllByText("ОРВИ")).toHaveLength(2);
    expect(screen.getAllByText("Покой")).toHaveLength(2);
    expect(screen.getByRole("img", { name: "Домой" })).toBeTruthy();
  });

  it("догружает следующую порцию по кнопке «Показать ещё»", async () => {
    api.listDispensings
      .mockResolvedValueOnce({
        items: [visit(3, "2026-12-13T10:00:00"), visit(2, "2026-12-12T10:00:00")],
        total: 3,
      })
      .mockResolvedValueOnce({
        items: [visit(1, "2026-12-10T10:00:00")],
        total: 3,
      });
    renderModal();
    await screen.findByText("13.12.2026 10:00");

    await fireEvent.click(screen.getByRole("button", { name: "Показать ещё" }));

    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenLastCalledWith({
        student_id: 1,
        limit: 50,
        offset: 2,
      }),
    );
    expect(await screen.findByText("10.12.2026 10:00")).toBeTruthy();
    expect(screen.getAllByRole("row")).toHaveLength(4);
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
