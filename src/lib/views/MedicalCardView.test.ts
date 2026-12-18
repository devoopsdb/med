import { render, screen, cleanup, fireEvent, waitFor, within } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const api = vi.hoisted(() => ({
  listStudentCards: vi.fn(),
  listDispensings: vi.fn(),
  createStudent: vi.fn(),
  updateStudentCard: vi.fn(),
  searchDictionary: vi.fn(),
}));

vi.mock("../api", () => api);

import MedicalCardView from "./MedicalCardView.svelte";
import { formatAge } from "../i18n/index.svelte";
import type { StudentCard } from "../api";

function card(overrides: Partial<StudentCard> = {}): StudentCard {
  return {
    student_id: 1,
    full_name: "Иван Иванов",
    birth_date: "2012-05-10",
    grade_name: "7А",
    comment: "Аллергия на пыль\nнаблюдение",
    illnesses: ["Qrip", "Angina"],
    allergies: ["Toz"],
    vaccinations: [{ name: "BCG", performed_on: "2012-05-10" }],
    ...overrides,
  };
}

const emptyCard: StudentCard = {
  student_id: 2,
  full_name: "Мария Петрова",
  birth_date: null,
  grade_name: null,
  comment: null,
  illnesses: [],
  allergies: [],
  vaccinations: [],
};

function renderView(onToast = vi.fn()) {
  const { container } = render(MedicalCardView, {
    props: { visible: true, onToast },
  });
  return { container, onToast };
}

afterEach(() => cleanup());

beforeEach(() => {
  for (const mock of Object.values(api)) {
    mock.mockReset();
  }
  api.listStudentCards.mockResolvedValue([card(), emptyCard]);
  api.listDispensings.mockResolvedValue({ items: [], total: 0 });
  api.searchDictionary.mockResolvedValue([]);
  api.createStudent.mockResolvedValue(
    card({
      student_id: 3,
      full_name: "Новый Ученик",
      birth_date: null,
      grade_name: null,
      comment: null,
      illnesses: [],
      allergies: [],
      vaccinations: [],
    }),
  );
  api.updateStudentCard.mockResolvedValue(card());
});

describe("MedicalCardView", () => {
  it("показывает таблицу медкарт с полями учеников", async () => {
    renderView();

    expect(await screen.findByRole("heading", { name: "Медкарты учеников" })).toBeTruthy();
    expect(await screen.findByText("Всего учеников: 2")).toBeTruthy();
    expect(screen.getByLabelText("Поиск ученика")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Добавить ученика" })).toBeTruthy();
    for (const header of [
      "ФИО",
      "Дата рождения",
      "Возраст",
      "Класс",
      "Перенесённые болезни",
      "Аллергии",
      "Прививки",
      "Комментарий",
    ]) {
      expect(screen.getByRole("columnheader", { name: header })).toBeTruthy();
    }

    expect(screen.getByText("Иван Иванов")).toBeTruthy();
    expect(screen.getByText("10.05.2012")).toBeTruthy();
    expect(screen.getByText(formatAge("2012-05-10"))).toBeTruthy();
    expect(screen.getByText("7А")).toBeTruthy();
    expect(screen.getByText("Qrip")).toBeTruthy();
    expect(screen.getByText("Angina")).toBeTruthy();
    expect(screen.getByText("Toz")).toBeTruthy();
    expect(screen.getByText("BCG — 10.05.2012")).toBeTruthy();
    expect(screen.getByText(/Аллергия на пыль/)).toBeTruthy();

    const emptyRow = screen.getByText("Мария Петрова").closest("tr") as HTMLElement;
    expect(within(emptyRow).getAllByText("—")).toHaveLength(7);
  });

  it("фильтрует медкарты поиском", async () => {
    renderView();
    await screen.findByText("Иван Иванов");

    api.listStudentCards.mockResolvedValue([emptyCard]);
    await fireEvent.input(screen.getByLabelText("Поиск ученика"), {
      target: { value: "мария" },
    });

    await waitFor(() => expect(api.listStudentCards).toHaveBeenLastCalledWith("мария"));
    expect(await screen.findByText("Мария Петрова")).toBeTruthy();
    expect(screen.queryByText("Иван Иванов")).toBeNull();
  });

  it("показывает пустое состояние при отсутствии учеников", async () => {
    api.listStudentCards.mockResolvedValue([]);
    renderView();

    expect(await screen.findByText("Ученики не найдены")).toBeTruthy();
    expect(screen.getByText("Всего учеников: 0")).toBeTruthy();
  });

  it("открывает модалку нового ученика и добавляет его в таблицу", async () => {
    const created = card({
      student_id: 3,
      full_name: "Новый Ученик",
      birth_date: null,
      grade_name: null,
      comment: null,
      illnesses: [],
      allergies: [],
      vaccinations: [],
    });
    api.createStudent.mockResolvedValue(created);
    api.listStudentCards.mockResolvedValueOnce([]).mockResolvedValueOnce([created]);
    const { onToast } = renderView();
    await screen.findByText("Ученики не найдены");

    await fireEvent.click(screen.getByRole("button", { name: "Добавить ученика" }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Новый ученик" })).toBeTruthy();

    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Новый Ученик" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() => expect(api.createStudent).toHaveBeenCalled());
    expect(onToast).toHaveBeenCalledWith("Ученик добавлен", "success");
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(await screen.findByText("Новый Ученик")).toBeTruthy();
  });

  it("редактирует карточку в модалке и обновляет таблицу", async () => {
    const updated = card({ comment: "Новый комментарий" });
    api.listStudentCards.mockResolvedValueOnce([card()]).mockResolvedValueOnce([updated]);
    api.updateStudentCard.mockResolvedValue(updated);
    const { onToast } = renderView();
    await screen.findByText("Иван Иванов");

    await fireEvent.click(screen.getByRole("button", { name: "Редактировать" }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Редактирование карточки" })).toBeTruthy();
    await fireEvent.input(screen.getByLabelText("Комментарий"), {
      target: { value: "Новый комментарий" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() => expect(api.updateStudentCard).toHaveBeenCalled());
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(await screen.findByText("Новый комментарий")).toBeTruthy();
    expect(onToast).toHaveBeenCalledWith("Карточка сохранена", "success");
  });

  it("открывает модалку визитов из строки ученика", async () => {
    api.listStudentCards.mockResolvedValue([card()]);
    renderView();
    await screen.findByText("Иван Иванов");

    await fireEvent.click(screen.getByRole("button", { name: "Визиты" }));

    expect(await screen.findByRole("dialog")).toBeTruthy();
    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenCalledWith({
        student_id: 1,
        limit: 3,
        offset: 0,
      }),
    );
    expect(await screen.findByRole("heading", { name: "Визиты" })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Закрыть" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
