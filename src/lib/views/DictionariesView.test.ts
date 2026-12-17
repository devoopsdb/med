import { render, screen, cleanup, fireEvent, waitFor, within } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const api = vi.hoisted(() => ({
  listStudents: vi.fn(),
  listMedications: vi.fn(),
  updateStudent: vi.fn(),
  updateMedication: vi.fn(),
  deleteStudent: vi.fn(),
  deleteMedication: vi.fn(),
  listDictionary: vi.fn(),
  renameDictionaryEntry: vi.fn(),
  deleteDictionaryEntry: vi.fn(),
}));

vi.mock("../api", () => api);

import DictionariesView from "./DictionariesView.svelte";
import type { MedicationSummary, StudentSummary } from "../api";

function student(id: number, name: string, dispensing = 0, total = 0): StudentSummary {
  return {
    id,
    full_name: name,
    dispensing_count: dispensing,
    total_quantity: total,
    created_at: "2026-01-01T00:00:00",
  };
}

const manyStudents: StudentSummary[] = Array.from({ length: 137 }, (_, index) =>
  student(index + 1, `Ученик ${String(index + 1).padStart(3, "0")}`, index, index * 2),
);

function renderView(students: StudentSummary[], medications: MedicationSummary[] = []) {
  api.listStudents.mockResolvedValue(students);
  api.listMedications.mockResolvedValue(medications);
  const onToast = vi.fn();
  const { container } = render(DictionariesView, {
    props: { visible: true, onToast },
  });
  return { onToast, container };
}

function studentsSection(container: HTMLElement): HTMLElement {
  const section = container.querySelector('section[aria-labelledby="students-title"]');
  expect(section).toBeTruthy();
  return section as HTMLElement;
}

/** Названия строк таблицы внутри указанного узла, без шапки. */
function bodyNames(root: HTMLElement): string[] {
  return within(root)
    .getAllByRole("row")
    .slice(1)
    .map((row) => row.querySelector("td")?.textContent?.trim() ?? "");
}

afterEach(() => cleanup());

beforeEach(() => {
  for (const mock of Object.values(api)) {
    mock.mockReset();
  }
  api.listDictionary.mockResolvedValue([]);
  api.updateStudent.mockResolvedValue(student(1, "Иванов Иван"));
  api.updateMedication.mockResolvedValue({} as MedicationSummary);
  api.deleteStudent.mockResolvedValue(undefined);
  api.deleteMedication.mockResolvedValue(undefined);
});

describe("DictionariesView", () => {
  it("показывает девять карточек, включая болезни, аллергии и прививки", async () => {
    const { container } = renderView([]);

    expect(await screen.findByRole("heading", { name: "Болезни" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Аллергии" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "Прививки" })).toBeTruthy();
    expect(await screen.findByText("Справочник болезней пока пуст")).toBeTruthy();
    expect(screen.getByText("Справочник аллергий пока пуст")).toBeTruthy();
    expect(screen.getByText("Справочник прививок пока пуст")).toBeTruthy();
    expect(container.querySelectorAll("section.section-card")).toHaveLength(9);
    expect(api.listDictionary).toHaveBeenCalledWith("illness");
    expect(api.listDictionary).toHaveBeenCalledWith("allergy");
    expect(api.listDictionary).toHaveBeenCalledWith("vaccination");
  });

  it("показывает пять учеников из 137 и полный счётчик", async () => {
    const { container } = renderView(manyStudents);

    expect(await screen.findByText("Ученик 001")).toBeTruthy();
    const section = studentsSection(container);
    expect(bodyNames(section)).toEqual([
      "Ученик 001",
      "Ученик 002",
      "Ученик 003",
      "Ученик 004",
      "Ученик 005",
    ]);
    expect(within(section).getByText("Всего в справочнике: 137")).toBeTruthy();
    expect(within(section).getByRole("button", { name: "Показать все" })).toBeTruthy();
  });

  it("не показывает кнопку, когда учеников не больше пяти", async () => {
    const { container } = renderView([student(1, "Анна"), student(2, "Борис"), student(3, "Вера")]);

    expect(await screen.findByText("Анна")).toBeTruthy();
    const section = studentsSection(container);
    expect(bodyNames(section)).toEqual(["Анна", "Борис", "Вера"]);
    expect(within(section).queryByRole("button", { name: "Показать все" })).toBeNull();
  });

  it("открывает окно со всеми учениками по кнопке", async () => {
    const { container } = renderView(manyStudents);
    const section = studentsSection(container);
    await screen.findByText("Ученик 001");

    await fireEvent.click(within(section).getByRole("button", { name: "Показать все" }));

    const dialog = container.querySelector('[aria-labelledby="student-modal-title"]');
    expect(dialog).toBeTruthy();
    expect(bodyNames(dialog as HTMLElement)).toHaveLength(137);
  });

  it("фильтрует учеников в окне и возвращает полный список при очистке", async () => {
    const { container } = renderView(manyStudents);
    await screen.findByText("Ученик 001");
    await fireEvent.click(
      within(studentsSection(container)).getByRole("button", { name: "Показать все" }),
    );
    const dialog = container.querySelector('[aria-labelledby="student-modal-title"]') as HTMLElement;
    const search = within(dialog).getByLabelText("Поиск по справочнику");

    await fireEvent.input(search, { target: { value: "Ученик 100" } });
    expect(bodyNames(dialog)).toEqual(["Ученик 100"]);

    await fireEvent.input(search, { target: { value: "нет такого" } });
    expect(within(dialog).getByText("Ничего не найдено")).toBeTruthy();

    await fireEvent.input(search, { target: { value: "" } });
    expect(bodyNames(dialog)).toHaveLength(137);
  });

  it("переносит переименование из окна в превью", async () => {
    const { container, onToast } = renderView(manyStudents);
    await screen.findByText("Ученик 001");
    await fireEvent.click(
      within(studentsSection(container)).getByRole("button", { name: "Показать все" }),
    );
    const dialog = container.querySelector('[aria-labelledby="student-modal-title"]') as HTMLElement;

    api.listStudents.mockResolvedValue([
      student(1, "Иванов Иван Григорьевич"),
      ...manyStudents.slice(1),
    ]);
    await fireEvent.click(within(dialog).getAllByRole("button", { name: "Переименовать" })[0]);
    await fireEvent.input(within(dialog).getByLabelText("ФИО"), {
      target: { value: "Иванов Иван Григорьевич" },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: "Сохранить" }));

    await waitFor(() =>
      expect(api.updateStudent).toHaveBeenCalledWith(1, "Иванов Иван Григорьевич"),
    );
    expect(
      await within(studentsSection(container)).findByText("Иванов Иван Григорьевич"),
    ).toBeTruthy();
    expect(onToast).toHaveBeenCalledWith("Справочник обновлён", "success");
  });

  it("закрывает окно по Escape", async () => {
    const { container } = renderView(manyStudents);
    await screen.findByText("Ученик 001");
    await fireEvent.click(
      within(studentsSection(container)).getByRole("button", { name: "Показать все" }),
    );
    expect(container.querySelector('[aria-labelledby="student-modal-title"]')).toBeTruthy();

    await fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() =>
      expect(container.querySelector('[aria-labelledby="student-modal-title"]')).toBeNull(),
    );
  });
});
