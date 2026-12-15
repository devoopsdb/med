import { render, screen, fireEvent, cleanup } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import DispensingModal from "./DispensingModal.svelte";
import type { DispensingRecord } from "../api";

function renderModal(mode: "create" | "edit" = "create", record?: DispensingRecord) {
  const onSaved = vi.fn();
  const onClose = vi.fn();
  const onToast = vi.fn();
  render(DispensingModal, {
    props: { mode, record, onSaved, onClose, onToast },
  });
  return { onSaved, onClose, onToast };
}

function createCalls() {
  return invoke.mock.calls.filter((call) => call[0] === "create_dispensing");
}

/** Запись для режима правки: момент выдачи фиксирован, чтобы вид поля был предсказуем. */
function issuedRecord(issuedAt: string): DispensingRecord {
  return {
    id: 7,
    student_id: 1,
    full_name: "Иван Иванов",
    issued_at: issuedAt,
    medications: [{ medication_id: 1, name: "Анальгин", quantity: 2 }],
    total_quantity: 2,
    diagnosis_name: null,
    note_name: null,
    grade_name: "7А",
    temperature: null,
    sent_home: false,
    first_aid: [],
    created_at: issuedAt,
    updated_at: issuedAt,
  };
}

afterEach(() => cleanup());

describe("DispensingModal", () => {
  beforeEach(() => {
    invoke.mockReset();
    invoke.mockImplementation(async (command: string) => {
      if (command === "search_students" || command === "search_medications") return [];
      if (command === "search_dictionary") return [];
      if (command === "create_dispensing") return {};
      return null;
    });
  });

  it("отправляет набор лекарств с количествами", async () => {
    const { onSaved } = renderModal();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Иван Иванов" },
    });
    await fireEvent.input(screen.getByLabelText("Класс"), {
      target: { value: "7А" },
    });

    await fireEvent.input(screen.getByLabelText("Лекарство"), {
      target: { value: "Анальгин" },
    });
    await fireEvent.input(screen.getByLabelText("Количество"), {
      target: { value: "2" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Добавить" }));

    await fireEvent.input(screen.getByLabelText("Лекарство"), {
      target: { value: "Аспирин" },
    });
    await fireEvent.input(screen.getByLabelText("Количество"), {
      target: { value: "1" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Добавить" }));

    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await vi.waitFor(() => expect(createCalls()).toHaveLength(1));

    const payload = createCalls()[0][1].input;
    expect(payload.full_name).toBe("Иван Иванов");
    expect(payload.grade).toBe("7А");
    expect(payload.medications).toEqual([
      { medication_name: "Анальгин", quantity: 2 },
      { medication_name: "Аспирин", quantity: 1 },
    ]);
    expect(onSaved).toHaveBeenCalledWith("create");
  });

  it("отправляет визит без лекарств", async () => {
    renderModal();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Иван Иванов" },
    });
    await fireEvent.input(screen.getByLabelText("Класс"), {
      target: { value: "7А" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await vi.waitFor(() => expect(createCalls()).toHaveLength(1));

    const payload = createCalls()[0][1].input;
    expect(payload.full_name).toBe("Иван Иванов");
    expect(payload.medications).toEqual([]);
  });

  it("не теряет набранное лекарство без количества", async () => {
    renderModal();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Иван Иванов" },
    });
    await fireEvent.input(screen.getByLabelText("Класс"), {
      target: { value: "7А" },
    });
    await fireEvent.input(screen.getByLabelText("Лекарство"), {
      target: { value: "Анальгин" },
    });
    await fireEvent.input(screen.getByLabelText("Количество"), {
      target: { value: "" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    expect(screen.getByText("Укажите количество лекарства")).toBeTruthy();
    expect(createCalls()).toHaveLength(0);
  });

  it("берёт количество из правки существующей строки", async () => {
    renderModal("edit", {
      id: 7,
      student_id: 1,
      full_name: "Иван Иванов",
      issued_at: "2026-12-10T09:15:00",
      medications: [{ medication_id: 1, name: "Анальгин", quantity: 2 }],
      total_quantity: 2,
      diagnosis_name: null,
      note_name: null,
      grade_name: "7А",
      temperature: null,
      sent_home: false,
      first_aid: [],
      created_at: "2026-12-10T09:15:00",
      updated_at: "2026-12-10T09:15:00",
    });

    const quantity = screen.getByLabelText("Количество Анальгин");
    await fireEvent.input(quantity, { target: { value: "3" } });

    invoke.mockImplementation(async (command: string) => {
      if (command.startsWith("search_")) return [];
      return {};
    });

    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await vi.waitFor(() => {
      const update = invoke.mock.calls.find((call) => call[0] === "update_dispensing");
      expect(update).toBeTruthy();
      const payload = update![1].input;
      expect(payload.medications).toEqual([{ medication_name: "Анальгин", quantity: 3 }]);
      expect(update![1].id).toBe(7);
    });
  });

  it("показывает время выдачи в 24-часовом виде без AM/PM", () => {
    // Нативный `input[type="time"]` в WebView2 следовал локали ОС и с 12-часовой
    // локалью показывал `AM/PM`; своё поле обязано остаться в 24 часах.
    renderModal("edit", issuedRecord("2026-12-10T09:15:00"));

    const time = screen.getByLabelText("Время выдачи") as HTMLInputElement;
    expect(time.value).toBe("09:15");
    expect(screen.getByRole("dialog").textContent ?? "").not.toMatch(/AM|PM/);
  });
});
