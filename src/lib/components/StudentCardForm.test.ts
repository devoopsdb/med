import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const api = vi.hoisted(() => ({
  createStudent: vi.fn(),
  updateStudentCard: vi.fn(),
  searchDictionary: vi.fn(),
}));

vi.mock("../api", () => api);

import StudentCardForm from "./StudentCardForm.svelte";
import type { StudentCard } from "../api";

function card(overrides: Partial<StudentCard> = {}): StudentCard {
  return {
    student_id: 1,
    full_name: "Иван Иванов",
    birth_date: "2012-05-10",
    grade_name: "7А",
    comment: "Старый комментарий",
    illnesses: ["Qrip"],
    allergies: ["Toz"],
    ...overrides,
  };
}

function renderForm(overrides: Record<string, unknown> = {}) {
  const onSaved = vi.fn();
  const onCancel = vi.fn();
  const onToast = vi.fn();
  render(StudentCardForm, {
    props: { mode: "create", onSaved, onCancel, onToast, ...overrides },
  });
  return { onSaved, onCancel, onToast };
}

afterEach(() => cleanup());

beforeEach(() => {
  for (const mock of Object.values(api)) {
    mock.mockReset();
  }
  api.searchDictionary.mockResolvedValue([]);
  api.createStudent.mockResolvedValue(card({ student_id: 3, full_name: "Иван Иванов" }));
  api.updateStudentCard.mockResolvedValue(card());
});

describe("StudentCardForm", () => {
  it("создаёт ученика с ФИО, датой рождения и классом", async () => {
    const { onSaved, onToast } = renderForm();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "  Иван Иванов  " },
    });
    await fireEvent.input(screen.getByLabelText("Дата рождения"), {
      target: { value: "10.05.2012" },
    });
    await fireEvent.input(screen.getByLabelText("Класс"), {
      target: { value: "7А" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() =>
      expect(api.createStudent).toHaveBeenCalledWith({
        full_name: "Иван Иванов",
        birth_date: "2012-05-10",
        grade: "7А",
        comment: null,
        illnesses: [],
        allergies: [],
      }),
    );
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(expect.anything(), "create"));
    expect(onToast).toHaveBeenCalledWith("Ученик добавлен", "success");
  });

  it("показывает ошибку при пустом ФИО и не сохраняет", async () => {
    renderForm();

    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    expect(await screen.findByText("Укажите ФИО")).toBeTruthy();
    expect(api.createStudent).not.toHaveBeenCalled();
  });

  it("отклоняет дату рождения в будущем", async () => {
    renderForm();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Иван Иванов" },
    });
    await fireEvent.input(screen.getByLabelText("Дата рождения"), {
      target: { value: "01.01.2999" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    expect(await screen.findByText("Дата рождения не может быть в будущем")).toBeTruthy();
    expect(api.createStudent).not.toHaveBeenCalled();
  });

  it("отклоняет несуществующую дату рождения", async () => {
    renderForm();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Иван Иванов" },
    });
    await fireEvent.input(screen.getByLabelText("Дата рождения"), {
      target: { value: "31.02.2020" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    expect(await screen.findByText("Укажите корректную дату рождения")).toBeTruthy();
    expect(api.createStudent).not.toHaveBeenCalled();
  });

  it("редактирует карточку с болезнями, аллергиями и комментарием", async () => {
    const updated = card({
      comment: "Новый\nкомментарий",
      illnesses: ["Angina"],
      allergies: ["Toz", "Pollen"],
    });
    api.updateStudentCard.mockResolvedValue(updated);
    const { onSaved, onToast } = renderForm({ mode: "edit", card: card() });

    expect(screen.getByRole("heading", { name: "Редактирование карточки" })).toBeTruthy();
    expect((screen.getByLabelText("ФИО") as HTMLInputElement).value).toBe("Иван Иванов");
    expect((screen.getByLabelText("Класс") as HTMLInputElement).value).toBe("7А");
    expect((screen.getByLabelText("Комментарий") as HTMLTextAreaElement).value).toBe(
      "Старый комментарий",
    );

    const illnessInput = screen.getByRole("combobox", { name: "Перенесённые болезни" });
    await fireEvent.input(illnessInput, { target: { value: "Angina" } });
    await fireEvent.keyDown(illnessInput, { key: "Enter" });
    const allergyInput = screen.getByRole("combobox", { name: "Аллергии" });
    await fireEvent.input(allergyInput, { target: { value: "Pollen" } });
    await fireEvent.keyDown(allergyInput, { key: "Enter" });
    await fireEvent.click(screen.getByRole("button", { name: "Удалить Qrip" }));
    await fireEvent.input(screen.getByLabelText("Комментарий"), {
      target: { value: "Новый\nкомментарий" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() =>
      expect(api.updateStudentCard).toHaveBeenCalledWith(1, {
        full_name: "Иван Иванов",
        birth_date: "2012-05-10",
        grade: "7А",
        comment: "Новый\nкомментарий",
        illnesses: ["Angina"],
        allergies: ["Toz", "Pollen"],
      }),
    );
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(updated, "edit"));
    expect(onToast).toHaveBeenCalledWith("Карточка сохранена", "success");
  });

  it("очищает дату рождения при редактировании", async () => {
    renderForm({ mode: "edit", card: card() });

    await fireEvent.click(screen.getByRole("button", { name: "Очистить дату рождения" }));
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() =>
      expect(api.updateStudentCard).toHaveBeenCalledWith(
        1,
        expect.objectContaining({ birth_date: null }),
      ),
    );
  });

  it("отменяет редактирование без сохранения", async () => {
    const { onCancel } = renderForm({ mode: "edit", card: card() });

    await fireEvent.click(screen.getByRole("button", { name: "Отмена" }));

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(api.updateStudentCard).not.toHaveBeenCalled();
  });

  it("показывает серверную ошибку при сохранении", async () => {
    api.createStudent.mockRejectedValue("Такой ученик уже существует в справочнике");
    const { onToast, onSaved } = renderForm();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Иван Иванов" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() =>
      expect(onToast).toHaveBeenCalledWith("Такой ученик уже существует в справочнике", "error"),
    );
    expect(onSaved).not.toHaveBeenCalled();
  });
});
