import { render, screen, fireEvent, cleanup, waitFor, within } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const { charts, getReportData } = vi.hoisted(() => ({
  charts: [] as Array<{ type: string; data: unknown; label: string }>,
  getReportData: vi.fn(),
}));

vi.mock("chart.js", () => {
  class FakeChart {
    static register() {}
    constructor(canvas: HTMLCanvasElement | null, config: { type: string; data: unknown }) {
      charts.push({
        type: config.type,
        data: config.data,
        label: canvas?.getAttribute("aria-label") ?? "",
      });
    }
    destroy() {}
  }
  return {
    Chart: FakeChart,
    BarController: {},
    BarElement: {},
    CategoryScale: {},
    Filler: {},
    LineController: {},
    LineElement: {},
    LinearScale: {},
    PointElement: {},
    Tooltip: {},
  };
});

vi.mock("../api", () => ({ getReportData }));

import ReportsView from "./ReportsView.svelte";
import { setLocale } from "../i18n/index.svelte";
import type { ReportPayload } from "../api";

function payload(overrides: Partial<ReportPayload> = {}): ReportPayload {
  return {
    kpi: {
      total_quantity: 120,
      visit_count: 17,
      unique_students: 12,
      unique_medications: 17,
      sent_home_count: 4,
      fever_count: 3,
    },
    medications: Array.from({ length: 17 }, (_, index) => ({
      medication_id: index + 1,
      name: `Лекарство ${String(index + 1).padStart(2, "0")}`,
      total_quantity: 20 - index,
      visit_count: 2,
    })),
    students: Array.from({ length: 12 }, (_, index) => ({
      student_id: index + 1,
      full_name: `Ученик ${String(index + 1).padStart(2, "0")}`,
      total_quantity: 12 - index,
      visit_count: 2,
    })),
    grades: [
      { name: "7А", total_quantity: 40, visit_count: 6 },
      { name: "8Б", total_quantity: 30, visit_count: 5 },
    ],
    diagnoses: [
      { name: "ОРВИ", total_quantity: 20, visit_count: 8 },
      { name: "Не указан", total_quantity: 10, visit_count: 4 },
    ],
    first_aid: [
      { name: "Промывание", visit_count: 5 },
      { name: "Перевязка", visit_count: 2 },
    ],
    temperature: [
      { key: "none", label: "Не измерялась", visit_count: 5 },
      { key: "low", label: "Менее 36.0", visit_count: 0 },
      { key: "normal", label: "36.0–36.9", visit_count: 7 },
      { key: "subfebrile", label: "37.0–37.9", visit_count: 2 },
      { key: "fever", label: "38.0–38.9", visit_count: 2 },
      { key: "high", label: "39.0 и выше", visit_count: 1 },
    ],
    dynamics_granularity: "day",
    dynamics: [
      { label: "10.12.2026", key: "2026-12-10", total_quantity: 60, visit_count: 9, sent_home_count: 2 },
      { label: "11.12.2026", key: "2026-12-11", total_quantity: 60, visit_count: 8, sent_home_count: 2 },
    ],
    weekday_activity: [
      { day_label: "Пн", total_quantity: 60, visit_count: 9 },
      { day_label: "Вт", total_quantity: 60, visit_count: 8 },
    ],
    hour_activity: [{ hour_label: "09", total_quantity: 60, visit_count: 9 }],
    ...overrides,
  };
}

function chartByLabel(fragment: string) {
  return charts.filter((chart) => chart.label.includes(fragment)).at(-1);
}

/** Имя именно canvas: секция карточки тоже имеет доступное имя по aria-labelledby. */
function canvasLabel(pattern: RegExp): string {
  const canvas = [...document.querySelectorAll("canvas")].find((node) =>
    pattern.test(node.getAttribute("aria-label") ?? ""),
  );
  return canvas?.getAttribute("aria-label") ?? "";
}

async function renderReports() {
  const onExportRange = vi.fn();
  render(ReportsView, { props: { visible: true, onExportRange } });
  await waitFor(() => expect(charts.length).toBeGreaterThanOrEqual(6));
  return { onExportRange };
}

beforeEach(() => {
  charts.length = 0;
  getReportData.mockReset();
  getReportData.mockResolvedValue(payload());
});

afterEach(() => cleanup());

describe("ReportsView", () => {
  it("рендерит шесть диаграмм и шесть показателей", async () => {
    await renderReports();

    const canvases = document.querySelectorAll("canvas");
    expect(canvases.length).toBe(6);

    expect(screen.getAllByText("Отправлены домой")).toHaveLength(2);
    expect(screen.getByText("С температурой ≥ 37.0")).toBeTruthy();
    expect(screen.getByText("24% от визитов")).toBeTruthy();
    expect(screen.queryByText("Структура выдачи")).toBeNull();
  });

  it("показывает в карточке не больше десяти позиций и кнопку с полным числом", async () => {
    await renderReports();

    const medications = chartByLabel("Расход препаратов");
    expect((medications?.data as { labels: string[] }).labels).toHaveLength(10);
    expect(screen.getByRole("button", { name: "Показать все: 17" })).toBeTruthy();
  });

  it("показывает пустое состояние вместо диаграмм", async () => {
    getReportData.mockResolvedValue(
      payload({
        kpi: {
          total_quantity: 0,
          visit_count: 0,
          unique_students: 0,
          unique_medications: 0,
          sent_home_count: 0,
          fever_count: 0,
        },
        medications: [],
        students: [],
        grades: [],
        diagnoses: [],
        first_aid: [],
        dynamics: [],
        weekday_activity: [],
        hour_activity: [],
      }),
    );

    const onExportRange = vi.fn();
    render(ReportsView, { props: { visible: true, onExportRange } });

    await waitFor(() =>
      expect(screen.getAllByText("Нет данных за выбранный период")).toHaveLength(6),
    );
    expect(document.querySelectorAll("canvas").length).toBe(0);
  });

  it("возвращает фокус на кнопку полного списка после закрытия", async () => {
    await renderReports();
    const button = screen.getByRole("button", { name: "Показать все: 17" });

    await fireEvent.click(button);
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(document.activeElement).not.toBe(button);

    await fireEvent.keyDown(window, { key: "Escape" });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(button);
    expect(screen.getByRole("button", { name: "Последние 30 дней" })).toBeTruthy();
  });

  it("не дозапрашивает отчёт после размонтирования", async () => {
    const { unmount } = render(ReportsView, { props: { visible: true, onExportRange: vi.fn() } });
    await waitFor(() => expect(document.querySelectorAll("canvas")).toHaveLength(6));

    await fireEvent.click(screen.getByRole("button", { name: "Произвольный период" }));
    await waitFor(() => expect(getReportData.mock.calls.length).toBe(2));

    // Выбор даты ставит таймер дебаунса; размонтирование обязано его снять.
    await fireEvent.click(screen.getAllByRole("button", { name: "Выберите дату" })[1]);
    const calendar = screen.getByRole("dialog", { name: "Выберите дату" });
    await fireEvent.click(within(calendar).getByRole("button", { name: "Предыдущий месяц" }));
    await fireEvent.click(within(calendar).getByRole("button", { name: "10" }));

    unmount();
    const callsAtUnmount = getReportData.mock.calls.length;
    await new Promise((resolve) => setTimeout(resolve, 600));
    expect(getReportData.mock.calls.length).toBe(callsAtUnmount);
  });

  it("помечает показанный период, когда произвольный диапазон некорректен", async () => {
    const { onExportRange } = await renderReports();
    const callsBefore = getReportData.mock.calls.length;

    await fireEvent.click(screen.getByRole("button", { name: "Произвольный период" }));
    await waitFor(() => expect(getReportData.mock.calls.length).toBe(callsBefore + 1));
    const loadedCustom = getReportData.mock.calls.at(-1)?.[0];
    const callsAfterLoad = getReportData.mock.calls.length;

    // Дату «по» уводим на два месяца назад: она становится раньше даты «с»
    // при любой текущей дате. Будущие даты календарь не даёт выбрать,
    // поэтому правим именно «по».
    await fireEvent.click(screen.getAllByRole("button", { name: "Выберите дату" })[1]);
    const calendar = screen.getByRole("dialog", { name: "Выберите дату" });
    await fireEvent.click(within(calendar).getByRole("button", { name: "Предыдущий месяц" }));
    await fireEvent.click(within(calendar).getByRole("button", { name: "Предыдущий месяц" }));
    await fireEvent.click(within(calendar).getByRole("button", { name: "1" }));

    await waitFor(() => expect(screen.getByText(/Показан отчёт за другой период/)).toBeTruthy(), {
      timeout: 3000,
    });

    const banner = screen.getByText(/Показан отчёт за другой период/).closest(".stale-banner") as HTMLElement;
    expect(within(banner).queryByRole("button", { name: "Повторить" })).toBeNull();
    expect(screen.getByText("120")).toBeTruthy();
    expect(getReportData.mock.calls.length).toBe(callsAfterLoad);
    expect(onExportRange).toHaveBeenLastCalledWith(loadedCustom);

    // Исправляем даты: выбираем сегодняшний день в текущем месяце — он всегда
    // не раньше даты «с» (29 дней назад).
    await fireEvent.click(screen.getAllByRole("button", { name: "Выберите дату" })[1]);
    const reopened = screen.getByRole("dialog", { name: "Выберите дату" });
    await fireEvent.click(within(reopened).getByRole("button", { name: "Следующий месяц" }));
    await fireEvent.click(within(reopened).getByRole("button", { name: "Следующий месяц" }));
    await fireEvent.click(
      within(reopened).getByRole("button", { name: String(new Date().getDate()) }),
    );

    await waitFor(() => expect(screen.queryByText(/Показан отчёт за другой период/)).toBeNull(), {
      timeout: 3000,
    });
    expect(getReportData.mock.calls.length).toBe(callsAfterLoad + 1);
    expect(document.querySelectorAll("canvas")).toHaveLength(6);
  });

  it("показывает загрузку до первого ответа, а не отсутствие данных", async () => {
    let resolveFirst: (value: ReportPayload) => void = () => {};
    getReportData.mockReturnValue(
      new Promise<ReportPayload>((resolve) => {
        resolveFirst = resolve;
      }),
    );

    render(ReportsView, { props: { visible: true, onExportRange: vi.fn() } });

    await waitFor(() => expect(screen.getAllByText("Данные загружаются…")).toHaveLength(6));
    expect(screen.queryByText("Нет данных за выбранный период")).toBeNull();
    expect(document.querySelectorAll("canvas")).toHaveLength(0);

    resolveFirst(payload());
    await waitFor(() => expect(document.querySelectorAll("canvas")).toHaveLength(6));
  });

  it("держит показанные диаграммы на экране, пока идёт обновление периода", async () => {
    await renderReports();
    expect(document.querySelectorAll("canvas")).toHaveLength(6);

    let resolveSecond: (value: ReportPayload) => void = () => {};
    getReportData.mockReturnValueOnce(
      new Promise<ReportPayload>((resolve) => {
        resolveSecond = resolve;
      }),
    );

    await fireEvent.click(screen.getByRole("button", { name: "Последние 7 дней" }));

    expect(document.querySelectorAll("canvas")).toHaveLength(6);
    expect(screen.getByText("Обновление…")).toBeTruthy();
    expect(screen.queryByText("Данные загружаются…")).toBeNull();
    expect(screen.queryByText("Нет данных за выбранный период")).toBeNull();

    resolveSecond(payload({ kpi: { ...payload().kpi, total_quantity: 7 } }));
    await waitFor(() => expect(screen.queryByText("Обновление…")).toBeNull());
    expect(document.querySelectorAll("canvas")).toHaveLength(6);
    expect(screen.getByText("7")).toBeTruthy();
  });

  it("при 17 позициях открывает модалку со всеми строками", async () => {
    await renderReports();

    await fireEvent.click(screen.getByRole("button", { name: "Показать все: 17" }));

    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("Лекарство 17")).toBeTruthy();
    expect(within(dialog).getByText("Итого")).toBeTruthy();
  });

  it("переключает объект отчёта, не перезапрашивая период", async () => {
    await renderReports();
    const callsBefore = getReportData.mock.calls.length;

    await fireEvent.click(screen.getByRole("button", { name: "Классы" }));

    await waitFor(() => {
      const persons = chartByLabel("Обращаемость");
      expect((persons?.data as { labels: string[] }).labels).toEqual(["7А", "8Б"]);
    });
    expect(getReportData.mock.calls.length).toBe(callsBefore);
  });

  it("переключает тему причин обращения и метрику динамики", async () => {
    await renderReports();

    await fireEvent.click(screen.getByRole("button", { name: "Первая помощь" }));
    await waitFor(() => {
      const reasons = chartByLabel("Причины обращения");
      expect((reasons?.data as { labels: string[] }).labels).toEqual(["Промывание", "Перевязка"]);
    });

    await fireEvent.click(screen.getByRole("button", { name: "Отправлены домой" }));
    await waitFor(() => {
      const dynamics = chartByLabel("Динамика выдачи");
      expect((dynamics?.data as { datasets: Array<{ data: number[] }> }).datasets[0].data).toEqual([2, 2]);
    });
  });

  it("открывает календарь для произвольного периода", async () => {
    await renderReports();

    await fireEvent.click(screen.getByRole("button", { name: "Произвольный период" }));
    const toggles = screen.getAllByRole("button", { name: "Выберите дату" });
    expect(toggles).toHaveLength(2);

    // Поле «С»: календарь открывается на месяце текущего значения (`29` дней назад).
    await fireEvent.click(toggles[0]);
    const dialog = screen.getByRole("dialog");
    await fireEvent.click(within(dialog).getByRole("button", { name: "3" }));

    const now = new Date();
    const from = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 29);
    const pad = (value: number) => String(value).padStart(2, "0");
    const expectedFrom = `${from.getFullYear()}-${pad(from.getMonth() + 1)}-03`;
    const expectedTo = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;

    await waitFor(
      () => {
        const last = getReportData.mock.calls.at(-1)?.[0];
        expect(last).toEqual({ kind: "custom", from_date: expectedFrom, to_date: expectedTo });
      },
      { timeout: 2000 },
    );
  });

  it("показывает сообщения вместо осей для пустых срезов", async () => {
    getReportData.mockResolvedValue(
      payload({
        medications: [],
        first_aid: [],
        temperature: [
          { key: "none", label: "Не измерялась", visit_count: 17 },
          { key: "low", label: "Менее 36.0", visit_count: 0 },
          { key: "normal", label: "36.0–36.9", visit_count: 0 },
          { key: "subfebrile", label: "37.0–37.9", visit_count: 0 },
          { key: "fever", label: "38.0–38.9", visit_count: 0 },
          { key: "high", label: "39.0 и выше", visit_count: 0 },
        ],
      }),
    );

    render(ReportsView, { props: { visible: true, onExportRange: vi.fn() } });

    await waitFor(() => expect(screen.getByText("Лекарства за период не выдавали")).toBeTruthy());
    expect(screen.getByText(/Температуру за период не измеряли/)).toBeTruthy();
    expect(screen.getByText(/Визитов без измерения: 17/)).toBeTruthy();
    expect(document.querySelectorAll("canvas")).toHaveLength(4);

    await fireEvent.click(screen.getByRole("button", { name: "Первая помощь" }));
    await waitFor(() =>
      expect(screen.getByText("Первую помощь за период не указывали")).toBeTruthy(),
    );
  });

  it("сообщает об отсутствии значений, когда вся серия нулевая", async () => {
    getReportData.mockResolvedValue(
      payload({
        medications: [],
        dynamics: [
          { label: "10.12.2026", key: "2026-12-10", total_quantity: 0, visit_count: 9, sent_home_count: 0 },
          { label: "11.12.2026", key: "2026-12-11", total_quantity: 0, visit_count: 8, sent_home_count: 0 },
        ],
        weekday_activity: [{ day_label: "Пн", total_quantity: 0, visit_count: 9 }],
        hour_activity: [{ hour_label: "09", total_quantity: 0, visit_count: 9 }],
      }),
    );

    render(ReportsView, { props: { visible: true, onExportRange: vi.fn() } });

    await waitFor(() =>
      expect(screen.getAllByText("За период нет значений по этой метрике")).toHaveLength(2),
    );
  });

  it("помечает данные как неустаревшие только после успешной загрузки", async () => {
    const onExportRange = vi.fn();
    getReportData.mockRejectedValueOnce(new Error("boom"));

    render(ReportsView, { props: { visible: true, onExportRange } });

    await waitFor(() => expect(screen.getByRole("status")).toBeTruthy());
    expect(screen.getAllByText("Данные не загружены").length).toBeGreaterThan(1);
    expect(screen.queryByText("Нет данных за выбранный период")).toBeNull();
    expect(onExportRange).not.toHaveBeenCalled();
  });

  it("сохраняет прежние показатели при ошибке и снимает баннер после повтора", async () => {
    const { onExportRange } = await renderReports();
    const callsBefore = onExportRange.mock.calls.length;

    getReportData.mockRejectedValueOnce(new Error("boom"));
    await fireEvent.click(screen.getByRole("button", { name: "Сегодня" }));

    await waitFor(() => expect(screen.getByRole("status")).toBeTruthy());
    expect(screen.getByText("120")).toBeTruthy();
    expect(onExportRange.mock.calls.length).toBe(callsBefore);

    await fireEvent.click(screen.getByRole("button", { name: "Повторить" }));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(onExportRange.mock.calls.at(-1)?.[0]).toEqual({ kind: "today" });
  });

  it("красит корзины температуры по тяжести", async () => {
    await renderReports();

    const colors = (chartByLabel("температуры")?.data as {
      datasets: Array<{ backgroundColor: string[] }>;
    }).datasets[0].backgroundColor;

    expect(colors).toEqual([
      "rgba(0, 102, 204, 0.25)",
      "rgba(0, 102, 204, 0.25)",
      "rgba(0, 102, 204, 0.25)",
      "rgba(0, 102, 204, 0.55)",
      "rgba(0, 102, 204, 1)",
      "rgba(0, 102, 204, 1)",
    ]);
  });

  it("не прячет столбец с неизвестным ключом корзины", async () => {
    getReportData.mockResolvedValue(
      payload({ temperature: [{ key: "unknown", label: "?", visit_count: 3 }] }),
    );

    render(ReportsView, { props: { visible: true, onExportRange: vi.fn() } });

    await waitFor(() => expect(chartByLabel("температуры")).toBeTruthy());
    expect(
      (chartByLabel("температуры")?.data as { datasets: Array<{ backgroundColor: string[] }> }).datasets[0]
        .backgroundColor,
    ).toEqual(["rgba(0, 102, 204, 1)"]);
  });

  it("дописывает к теме диаграммы число позиций и лидера", async () => {
    await renderReports();

    const label = canvasLabel(/^Расход препаратов/);

    expect(label).toContain("Позиций: 17");
    expect(label).toContain("Лекарство 01");
    expect(label).toContain("20");
  });

  it("не склоняет число позиций для среза из одной позиции", async () => {
    getReportData.mockResolvedValue(
      payload({ medications: [{ medication_id: 1, name: "Одно", total_quantity: 5, visit_count: 1 }] }),
    );

    render(ReportsView, { props: { visible: true, onExportRange: vi.fn() } });

    await waitFor(() => expect(canvasLabel(/^Расход препаратов/)).toBeTruthy());
    const label = canvasLabel(/^Расход препаратов/);

    expect(label).toContain("Позиций: 1");
    expect(label).not.toContain("1 позиций");
  });

  it("перезапрашивает отчёт при смене языка", async () => {
    // Базовый язык набора — ru (src/test-setup.ts), поэтому меняем на az и обратно.
    await renderReports();
    const callsBefore = getReportData.mock.calls.length;

    setLocale("az");
    await waitFor(() => expect(getReportData.mock.calls.length).toBeGreaterThan(callsBefore));

    const afterAz = getReportData.mock.calls.length;
    setLocale("ru");
    await waitFor(() => expect(getReportData.mock.calls.length).toBeGreaterThan(afterAz));
  });

  it("держит порядок равенства метрик при любой выбранной метрике", async () => {
    // Равные штуки и визиты: порядок определяет только правило бэкенда.
    getReportData.mockResolvedValue(
      payload({
        students: [
          { student_id: 1, full_name: "Zaur", total_quantity: 5, visit_count: 2 },
          { student_id: 2, full_name: "Şərəf", total_quantity: 5, visit_count: 2 },
        ],
        grades: [
          { name: "10А", total_quantity: 5, visit_count: 2 },
          { name: "8А", total_quantity: 5, visit_count: 2 },
        ],
      }),
    );

    await renderReports();

    const labels = () => (chartByLabel("Обращаемость")?.data as { labels: string[] }).labels;
    const personsCard = () =>
      within(screen.getByRole("region", { name: "Кто обращается" }) as HTMLElement);
    expect(labels()).toEqual(["Şərəf", "Zaur"]);

    await fireEvent.click(personsCard().getByRole("button", { name: "Визитов" }));
    await waitFor(() => expect(labels()).toEqual(["Şərəf", "Zaur"]));

    await fireEvent.click(personsCard().getByRole("button", { name: "Классы" }));
    await waitFor(() => expect(labels()).toEqual(["8А", "10А"]));

    await fireEvent.click(personsCard().getByRole("button", { name: "Лекарств" }));
    await waitFor(() => expect(labels()).toEqual(["8А", "10А"]));
  });

  it("открывает модалку полного списка в том же порядке, что и диаграмма", async () => {
    getReportData.mockResolvedValue(
      payload({
        students: [
          { student_id: 1, full_name: "Zaur", total_quantity: 5, visit_count: 2 },
          { student_id: 2, full_name: "Şərəf", total_quantity: 5, visit_count: 2 },
        ],
      }),
    );

    await renderReports();
    await fireEvent.click(
      within(screen.getByRole("region", { name: "Кто обращается" }) as HTMLElement).getByRole("button", {
        name: "Показать все: 2",
      }),
    );

    const dialog = screen.getByRole("dialog");
    const names = within(dialog)
      .getAllByRole("row")
      .slice(1, -1)
      .map((row) => row.querySelectorAll("td")[1]?.textContent);
    expect(names).toEqual(["Şərəf", "Zaur"]);
  });
});
