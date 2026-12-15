import { render, screen, cleanup } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const { charts, destroyed } = vi.hoisted(() => ({
  charts: [] as Array<{ type: string; data: unknown }>,
  destroyed: { count: 0 },
}));

vi.mock("chart.js", () => {
  class FakeChart {
    static register() {}
    constructor(_canvas: HTMLCanvasElement | null, config: { type: string; data: unknown }) {
      charts.push({ type: config.type, data: config.data });
    }
    destroy() {
      destroyed.count += 1;
    }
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

import ReportChartCard from "./ReportChartCard.svelte";

function props(overrides: Record<string, unknown> = {}) {
  return {
    titleId: "card-title",
    title: "Расход препаратов",
    ariaLabel: "Расход препаратов. Позиций: 1",
    emptyNote: "",
    visible: true,
    config: { type: "bar" as const, labels: ["Анальгин"], values: [3] },
    ...overrides,
  };
}

beforeEach(() => {
  charts.length = 0;
  destroyed.count = 0;
});

afterEach(() => cleanup());

describe("ReportChartCard", () => {
  it("рисует диаграмму с ролью изображения и доступным именем", () => {
    render(ReportChartCard, { props: props() });

    const canvas = document.querySelector("canvas");
    expect(canvas?.getAttribute("role")).toBe("img");
    expect(canvas?.getAttribute("aria-label")).toBe("Расход препаратов. Позиций: 1");
    expect(charts).toHaveLength(1);
    expect(charts[0].type).toBe("bar");
  });

  it("показывает сообщение вместо холста, когда карточка пуста", () => {
    render(ReportChartCard, { props: props({ emptyNote: "Лекарства за период не выдавали", config: null }) });

    expect(document.querySelector("canvas")).toBeNull();
    expect(screen.getByText("Лекарства за период не выдавали")).toBeTruthy();
    expect(charts).toHaveLength(0);
  });

  it("не строит диаграмму, пока вкладка скрыта", () => {
    render(ReportChartCard, { props: props({ visible: false }) });

    expect(charts).toHaveLength(0);
  });

  it("уничтожает диаграмму при размонтировании", () => {
    const { unmount } = render(ReportChartCard, { props: props() });
    expect(charts).toHaveLength(1);

    unmount();
    expect(destroyed.count).toBe(1);
  });
});
