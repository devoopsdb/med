import { render, screen, fireEvent, cleanup } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import DispensingView from "./DispensingView.svelte";

const record = {
  id: 1,
  student_id: 1,
  full_name: "Иван Иванов",
  issued_at: "2026-12-10T09:15:00",
  medications: [
    { medication_id: 1, name: "Анальгин", quantity: 2 },
    { medication_id: 2, name: "Аспирин", quantity: 1 },
  ],
  total_quantity: 3,
  diagnosis_name: null,
  note_name: null,
  grade_name: "7А",
  temperature: null,
  sent_home: false,
  first_aid: [],
  created_at: "2026-12-10T09:15:00",
  updated_at: "2026-12-10T09:15:00",
};

function listCalls() {
  return invoke.mock.calls.filter((call) => call[0] === "list_dispensings");
}

afterEach(() => cleanup());

describe("DispensingView", () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === "list_dispensings") {
        return { items: [record], total: 1 };
      }
      if (command.startsWith("search_")) return [];
      return null;
    });
  });

  it("показывает визит одной строкой с лекарствами и количеством", async () => {
    render(DispensingView, { props: { visible: true, onToast: () => {} } });

    await screen.findByText("Иван Иванов");

    const rows = document.querySelectorAll("tbody tr");
    expect(rows).toHaveLength(1);

    const rowText = rows[0].textContent ?? "";
    expect(rowText).toContain("Анальгин");
    expect(rowText).toContain("2");
    expect(rowText).toContain("Аспирин");
    expect(rowText).toContain("7А");
    expect(screen.queryByRole("img", { name: "Домой" })).toBeNull();
    // Пустые необязательные поля оставляют ячейку пустой, без прочерка.
    const cells = rows[0].querySelectorAll("td");
    expect(cells[4].textContent?.trim()).toBe("");
    expect(cells[5].textContent?.trim()).toBe("");
    expect(cells[7].textContent?.trim()).toBe("");
  });

  it("показывает действия кнопками-иконками с доступными именами", async () => {
    render(DispensingView, { props: { visible: true, onToast: () => {} } });

    await screen.findByText("Иван Иванов");

    expect(screen.getByRole("button", { name: "Редактировать" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Удалить" })).toBeTruthy();
    // Текст действий больше не рендерится: имя живёт только в aria-label.
    expect(screen.queryByText("Редактировать")).toBeNull();
  });

  it("отмечает отправленную домой выдачу иконкой", async () => {
    invoke.mockImplementation(async (command: string) => {
      if (command === "list_dispensings") {
        return { items: [{ ...record, sent_home: true }], total: 1 };
      }
      if (command.startsWith("search_")) return [];
      return null;
    });

    render(DispensingView, { props: { visible: true, onToast: () => {} } });

    await screen.findByText("Иван Иванов");

    expect(screen.getByRole("img", { name: "Домой" })).toBeTruthy();
  });

  it("передаёт текст поиска в запрос журнала", async () => {
    render(DispensingView, { props: { visible: true, onToast: () => {} } });

    await screen.findByText("Иван Иванов");
    invoke.mockClear();
    invoke.mockImplementation(async () => ({ items: [], total: 0 }));

    const search = screen.getByLabelText("Быстрый поиск по журналу");
    await fireEvent.input(search, { target: { value: "аспирин" } });

    await vi.waitFor(() => {
      const calls = listCalls();
      expect(calls.length).toBeGreaterThan(0);
      const filter = calls[calls.length - 1][1].filter;
      expect(filter.search).toBe("аспирин");
    });
  });
});
