<script lang="ts">
  import type { Snippet } from "svelte";
  import { Chart } from "chart.js";
  import { buildChartConfig, type ChartConfigInput } from "../chart";

  // Карточка владеет только холстом и его жизненным циклом: форма диаграммы
  // приходит из `buildChartConfig`, а тумблеры и кнопки — сниппетом из
  // страницы, потому что они меняют состояние страницы, а не карточки.
  interface Props {
    titleId: string;
    title: string;
    ariaLabel: string;
    /** Пустая строка означает «есть данные»: текст приходит из `emptyMessage`. */
    emptyNote: string;
    visible: boolean;
    config: ChartConfigInput | null;
    controls?: Snippet;
  }

  let { titleId, title, ariaLabel, emptyNote, visible, config, controls }: Props = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);

  const drawable = $derived(emptyNote === "" && config !== null);

  // Холст не интерактивен, а доступное имя живёт именно на нём: так диаграмму
  // находят и скринридер, и тесты страницы, поэтому `role="img"` стоит на
  // холсте вопреки консервативному правилу Svelte a11y.
  $effect(() => {
    const node = canvas;
    const input = config;
    if (!visible || !drawable || !node || !input) {
      return;
    }
    const chart = new Chart(node, buildChartConfig(input));
    return () => chart.destroy();
  });
</script>

<section class="chart-card" aria-labelledby={titleId}>
  <header class="chart-head">
    <h3 id={titleId}>{title}</h3>
    <div class="chart-controls">
      {@render controls?.()}
    </div>
  </header>
  {#if drawable && config}
    <div class="canvas-wrap">
      <!-- svelte-ignore a11y_no_interactive_element_to_noninteractive_role -->
      <canvas bind:this={canvas} role="img" aria-label={ariaLabel}></canvas>
    </div>
  {:else}
    <p class="empty-note">{emptyNote}</p>
  {/if}
</section>

<style>
  .chart-card {
    padding: 20px 22px 16px;
    background: var(--white);
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    min-width: 0;
  }

  .chart-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 10px;
    margin-bottom: 14px;
  }

  .chart-head h3 {
    font-size: 17px;
  }

  .chart-controls {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
  }

  .canvas-wrap {
    position: relative;
    height: 250px;
  }

  .canvas-wrap canvas {
    width: 100% !important;
    height: 100% !important;
  }
</style>
