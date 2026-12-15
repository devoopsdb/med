// Конфигурация диаграмм отчёта. Вынесена из представления, чтобы шесть
// карточек перестали повторять одни и те же опции: карточка отвечает за
// жизненный цикл холста, а форму диаграммы собирает эта функция.

import type { ChartConfiguration } from "chart.js";
import {
  BarController,
  BarElement,
  CategoryScale,
  Chart,
  Filler,
  LineController,
  LineElement,
  LinearScale,
  PointElement,
  Tooltip,
} from "chart.js";

// Регистрируется только используемое: bar для пяти диаграмм и line для
// динамики. Новый тип диаграммы требует дописать сюда его контроллер, шкалу и
// элементы, иначе Chart.js бросит ошибку уже при построении.
Chart.register(
  BarController,
  BarElement,
  CategoryScale,
  Filler,
  LineController,
  LineElement,
  LinearScale,
  PointElement,
  Tooltip,
);

/** Один акцент: второй синий на светлых поверхностях запрещён. */
export const ACCENT = "#0066cc";
const INK_TICKS = "#515154";
const GRID_COLOR = "#ececee";
const AREA_FILL = "rgba(0, 102, 204, 0.08)";

export interface ChartConfigInput {
  type: "bar" | "line";
  labels: string[];
  values: number[];
  /** Один цвет или по цвету на столбец — так кодируется тяжесть температуры. */
  colors?: string | string[];
  horizontal?: boolean;
  tickSize?: number;
  barThickness?: number;
  borderRadius?: number;
}

function baseOptions(horizontal: boolean, tickSize: number) {
  return {
    responsive: true,
    maintainAspectRatio: false,
    animation: false as const,
    plugins: {
      legend: { display: false },
    },
    scales: {
      x: {
        grid: { display: horizontal, color: GRID_COLOR },
        ticks: {
          color: INK_TICKS,
          font: { size: tickSize },
          maxRotation: 0,
          autoSkip: true,
          autoSkipPadding: 12,
        },
      },
      y: {
        beginAtZero: true,
        grid: { display: !horizontal, color: GRID_COLOR },
        ticks: { color: INK_TICKS, font: { size: tickSize } },
      },
    },
  };
}

/** Собирает конфигурацию Chart.js из плоского ряда карточки. */
export function buildChartConfig(input: ChartConfigInput): ChartConfiguration {
  const { labels, values, colors = ACCENT } = input;
  const horizontal = input.horizontal ?? false;
  const options = baseOptions(horizontal, input.tickSize ?? 14);

  if (input.type === "line") {
    return {
      type: "line",
      data: {
        labels,
        datasets: [
          {
            data: values,
            borderColor: ACCENT,
            backgroundColor: AREA_FILL,
            borderWidth: 2,
            pointRadius: 2,
            tension: 0.25,
            fill: true,
          },
        ],
      },
      options,
    };
  }

  return {
    type: "bar",
    data: {
      labels,
      datasets: [
        {
          data: values,
          backgroundColor: colors,
          borderRadius: input.borderRadius ?? 6,
          barThickness: input.barThickness ?? 16,
        },
      ],
    },
    options: { ...options, indexAxis: horizontal ? "y" : "x" },
  };
}
