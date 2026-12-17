import { render, screen, cleanup, fireEvent, waitFor, within } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const api = vi.hoisted(() => ({
  listStudents: vi.fn(),
  getStudentCard: vi.fn(),
  listDispensings: vi.fn(),
  createStudent: vi.fn(),
  updateStudentCard: vi.fn(),
  searchDictionary: vi.fn(),
  searchStudents: vi.fn(),
}));

vi.mock("../api", () => api);

import MedicalCardView from "./MedicalCardView.svelte";
import { formatAge } from "../i18n/index.svelte";
import type { DispensingRecord, StudentCard, StudentSummary } from "../api";

function student(id: number, name: string): StudentSummary {
  return {
    id,
    full_name: name,
    dispensing_count: 0,
    total_quantity: 0,
    created_at: "2026-01-01T00:00:00",
  };
}

function card(overrides: Partial<StudentCard> = {}): StudentCard {
  return {
    student_id: 1,
    full_name: "Иван Иванов",
    birth_date: "2012-05-10",
    grade_name: "7А",
    comment: "Аллергия на пыль\nнаблюдение",
    illnesses: ["Qrip", "Angina"],
    allergies: ["Toz"],
    ...overrides,
  };
}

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
  api.listStudents.mockResolvedValue([student(1, "Иван Иванов"), student(2, "Мария Петрова")]);
  api.getStudentCard.mockResolvedValue(card());
  api.listDispensings.mockResolvedValue({ items: [], total: 0 });
  api.searchDictionary.mockResolvedValue([]);
  api.searchStudents.mockResolvedValue([]);
  api.createStudent.mockResolvedValue(card({ student_id: 3, full_name: "Новый Ученик" }));
  api.updateStudentCard.mockResolvedValue(card());
});

describe("MedicalCardView", () => {
  it("загружает список учеников и открывает карточку выбранного", async () => {
    renderView();

    const item = await screen.findByRole("button", { name: "Иван Иванов" });
    await fireEvent.click(item);

    await waitFor(() => expect(api.getStudentCard).toHaveBeenCalledWith(1));
    expect(await screen.findByRole("heading", { name: "Иван Иванов" })).toBeTruthy();
    expect(screen.getByText("10.05.2012")).toBeTruthy();
    expect(screen.getByText(`Возраст: ${formatAge("2012-05-10")}`)).toBeTruthy();
    expect(screen.getByText("Класс: 7А")).toBeTruthy();
    expect(screen.getByText("Qrip")).toBeTruthy();
    expect(screen.getByText("Angina")).toBeTruthy();
    expect(screen.getByText("Toz")).toBeTruthy();
    expect(screen.getByText(/Аллергия на пыль/)).toBeTruthy();
    expect(screen.getByText(/наблюдение/)).toBeTruthy();
  });

  it("фильтрует список учеников поиском", async () => {
    renderView();
    await screen.findByRole("button", { name: "Иван Иванов" });

    api.listStudents.mockResolvedValue([student(2, "Мария Петрова")]);
    const search = screen.getByLabelText("Поиск ученика");
    await fireEvent.input(search, { target: { value: "мария" } });

    await waitFor(() => expect(api.listStudents).toHaveBeenLastCalledWith("мария"));
    expect(await screen.findByRole("button", { name: "Мария Петрова" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Иван Иванов" })).toBeNull();
  });

  it("показывает пустые значения карточки без возраста", async () => {
    api.getStudentCard.mockResolvedValue(
      card({
        birth_date: null,
        grade_name: null,
        comment: null,
        illnesses: [],
        allergies: [],
      }),
    );
    renderView();

    await fireEvent.click(await screen.findByRole("button", { name: "Иван Иванов" }));

    expect(await screen.findByRole("heading", { name: "Иван Иванов" })).toBeTruthy();
    expect(screen.getByText("Возраст: —")).toBeTruthy();
    expect(screen.getByText("Класс: —")).toBeTruthy();
    expect(screen.queryByText("10.05.2012")).toBeNull();
    expect(screen.getAllByText("—").length).toBeGreaterThanOrEqual(4);
  });

  it("показывает три последних визита с деталями", async () => {
    api.listDispensings.mockResolvedValue({
      items: [
        visit(3, "2026-12-12T10:00:00", { sent_home: true }),
        visit(2, "2026-12-11T10:00:00"),
        visit(1, "2026-12-10T10:00:00"),
      ],
      total: 5,
    });
    renderView();

    await fireEvent.click(await screen.findByRole("button", { name: "Иван Иванов" }));

    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenCalledWith({
        student_id: 1,
        limit: 3,
        offset: 0,
      }),
    );
    const visitsSection = await screen.findByRole("region", { name: "Последние визиты" });
    expect(within(visitsSection).getAllByRole("listitem")).toHaveLength(3);
    expect(within(visitsSection).getByText("12.12.2026 10:00")).toBeTruthy();
    expect(within(visitsSection).getAllByText("Анальгин × 2").length).toBeGreaterThan(0);
    expect(within(visitsSection).getAllByText("Холод").length).toBeGreaterThan(0);
    expect(within(visitsSection).getAllByText("ОРВИ").length).toBeGreaterThan(0);
    expect(within(visitsSection).getAllByText("Покой").length).toBeGreaterThan(0);
    expect(within(visitsSection).getByRole("img", { name: "Домой" })).toBeTruthy();
  });

  it("показывает сообщение об отсутствии визитов", async () => {
    renderView();
    await fireEvent.click(await screen.findByRole("button", { name: "Иван Иванов" }));

    expect(await screen.findByText("Визитов пока нет")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Вся история визитов" })).toBeNull();
  });

  it("открывает форму нового ученика в правой панели", async () => {
    renderView();

    await fireEvent.click(await screen.findByRole("button", { name: "Добавить ученика" }));

    expect(screen.getByRole("heading", { name: "Новый ученик" })).toBeTruthy();
    expect(screen.getByLabelText("ФИО")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Отмена" })).toBeTruthy();
  });

  it("создаёт ученика из вкладки и открывает его карточку", async () => {
    const created = card({
      student_id: 3,
      full_name: "Новый Ученик",
      birth_date: null,
      grade_name: null,
      comment: null,
      illnesses: [],
      allergies: [],
    });
    api.createStudent.mockResolvedValue(created);
    api.getStudentCard.mockResolvedValue(created);
    api.listStudents.mockResolvedValue([student(3, "Новый Ученик")]);
    const { onToast } = renderView();

    await fireEvent.click(await screen.findByRole("button", { name: "Добавить ученика" }));
    await fireEvent.input(screen.getByLabelText("ФИО"), {
      target: { value: "Новый Ученик" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() => expect(api.createStudent).toHaveBeenCalled());
    expect(await screen.findByRole("heading", { name: "Новый Ученик" })).toBeTruthy();
    expect(onToast).toHaveBeenCalledWith("Ученик добавлен", "success");
  });

  it("редактирует карточку и возвращается в режим просмотра", async () => {
    const updated = card({ comment: "Обновлённый комментарий" });
    api.updateStudentCard.mockResolvedValue(updated);
    const { onToast } = renderView();

    await fireEvent.click(await screen.findByRole("button", { name: "Иван Иванов" }));
    await screen.findByRole("heading", { name: "Иван Иванов" });
    await fireEvent.click(screen.getByRole("button", { name: "Редактировать" }));

    expect(screen.getByRole("heading", { name: "Редактирование карточки" })).toBeTruthy();
    await fireEvent.input(screen.getByLabelText("Комментарий"), {
      target: { value: "Обновлённый комментарий" },
    });
    await fireEvent.click(screen.getByRole("button", { name: "Сохранить" }));

    await waitFor(() => expect(api.updateStudentCard).toHaveBeenCalled());
    expect(await screen.findByRole("heading", { name: "Иван Иванов" })).toBeTruthy();
    expect(screen.getByText("Обновлённый комментарий")).toBeTruthy();
    expect(onToast).toHaveBeenCalledWith("Карточка сохранена", "success");
  });

  it("открывает полную историю визитов по кнопке", async () => {
    api.listDispensings.mockImplementation(async (filter: { limit?: number }) => {
      if (filter.limit === 3) {
        return {
          items: [
            visit(3, "2026-12-12T10:00:00"),
            visit(2, "2026-12-11T10:00:00"),
            visit(1, "2026-12-10T10:00:00"),
          ],
          total: 5,
        };
      }
      return {
        items: [
          visit(5, "2026-12-14T10:00:00"),
          visit(4, "2026-12-13T10:00:00"),
          visit(3, "2026-12-12T10:00:00"),
          visit(2, "2026-12-11T10:00:00"),
          visit(1, "2026-12-10T10:00:00"),
        ],
        total: 5,
      };
    });
    renderView();

    await fireEvent.click(await screen.findByRole("button", { name: "Иван Иванов" }));
    await screen.findByText("12.12.2026 10:00");
    await fireEvent.click(screen.getByRole("button", { name: "Вся история визитов" }));

    const dialog = await screen.findByRole("dialog");
    expect(dialog).toBeTruthy();
    await waitFor(() =>
      expect(api.listDispensings).toHaveBeenCalledWith({
        student_id: 1,
        limit: 50,
        offset: 0,
      }),
    );
    expect(await screen.findByText("14.12.2026 10:00")).toBeTruthy();
  });
});
