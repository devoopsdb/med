<script lang="ts">
  import { formatDisplayDate, parseDisplayDate, todayIso } from "../dates";
  import { floating } from "../floating";
  import { calendarMonth, calendarWeekdays } from "../i18n/calendar";
  import { t } from "../i18n/index.svelte";

  interface Props {
    id?: string;
    /** Значение в формате `YYYY-MM-DD`. */
    value: string;
    invalid?: boolean;
    ariaLabel: string;
    onSelect: (value: string) => void;
    /** Сырой текст поля: позволяет форме показать ошибку неполной или несуществующей даты. */
    onRawInput?: (raw: string) => void;
  }

  let { id, value, invalid = false, ariaLabel, onSelect, onRawInput }: Props = $props();

  const pad2 = (n: number) => String(n).padStart(2, "0");
  const MIN_YEAR = 1900;

  let open = $state(false);
  let draft = $state("");
  let viewYear = $state(new Date().getFullYear());
  let viewMonth = $state(new Date().getMonth());
  let root: HTMLDivElement | undefined = $state();

  // Внешнее значение (в том числе кнопка «Сейчас») приводит поле к формату.
  // Эффект читает только `value`, поэтому ручной ввод не затирается.
  $effect(() => {
    draft = formatDisplayDate(value);
  });

  let months = $derived(
    Array.from({ length: 12 }, (_, index) => capitalize(calendarMonth(index))),
  );

  let years = $derived.by(() => {
    const maxYear = Math.max(new Date().getFullYear(), viewYear);
    const minYear = Math.min(MIN_YEAR, viewYear);
    return Array.from({ length: maxYear - minYear + 1 }, (_, index) => maxYear - index);
  });

  let weekdays = $derived(calendarWeekdays());

  let cells = $derived.by(() => {
    const offset = (new Date(viewYear, viewMonth, 1).getDay() + 6) % 7;
    const total = new Date(viewYear, viewMonth + 1, 0).getDate();
    const out: Array<{ iso: string; day: number } | null> = [];
    for (let index = 0; index < offset; index += 1) {
      out.push(null);
    }
    for (let day = 1; day <= total; day += 1) {
      out.push({
        iso: `${viewYear}-${pad2(viewMonth + 1)}-${pad2(day)}`,
        day,
      });
    }
    while (out.length % 7 !== 0) {
      out.push(null);
    }
    return out;
  });

  function capitalize(value: string): string {
    return value.charAt(0).toUpperCase() + value.slice(1);
  }

  function openCalendar() {
    const base = parseDisplayDate(draft) ?? value ?? "";
    const fallback = /^\d{4}-\d{2}-\d{2}$/.test(base) ? base : todayIso();
    viewYear = Number(fallback.slice(0, 4));
    viewMonth = Number(fallback.slice(5, 7)) - 1;
    open = true;
  }

  function toggle() {
    if (open) {
      open = false;
    } else {
      openCalendar();
    }
  }

  function shift(months: number) {
    const next = new Date(viewYear, viewMonth + months, 1);
    viewYear = next.getFullYear();
    viewMonth = next.getMonth();
  }

  function choose(iso: string) {
    if (iso > todayIso()) return;
    onRawInput?.(formatDisplayDate(iso));
    onSelect(iso);
    draft = formatDisplayDate(iso);
    open = false;
  }

  function onInput(event: Event) {
    draft = (event.currentTarget as HTMLInputElement).value;
    const iso = parseDisplayDate(draft);
    onRawInput?.(draft);
    if (iso) onSelect(iso);
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && open) {
      open = false;
    }
  }

  function onPointerDown(event: PointerEvent) {
    if (open && root && !root.contains(event.target as Node)) {
      open = false;
    }
  }
</script>

<svelte:window onkeydown={onKeydown} onpointerdown={onPointerDown} />

<div class="date-field" bind:this={root}>
  <div class="date-row">
    <input
      {id}
      class="input date-input"
      type="text"
      value={draft}
      placeholder={t("reports.datePlaceholder")}
      aria-label={ariaLabel}
      aria-invalid={invalid}
      oninput={onInput}
    />
    <button
      type="button"
      class="calendar-toggle"
      aria-label={t("calendar.pick")}
      aria-expanded={open}
      onclick={toggle}
    >
      <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
        <rect x="2.5" y="3.5" width="11" height="10" rx="2" />
        <path d="M2.5 6.5h11M5.5 2.5v2M10.5 2.5v2" />
      </svg>
    </button>
  </div>

  {#if open}
    <div
      class="calendar"
      role="dialog"
      aria-label={t("calendar.pick")}
      use:floating={{ anchor: root, gap: 8 }}
    >
      <header class="calendar-head">
        <button
          type="button"
          class="nav"
          aria-label={t("calendar.prev")}
          onclick={() => shift(-1)}
        >
          ‹
        </button>
        <span class="calendar-selects">
          <span class="select-wrap month-select">
            <select
              class="select"
              aria-label={t("calendar.monthSelect")}
              bind:value={viewMonth}
            >
              {#each months as label, index (index)}
                <option value={index}>{label}</option>
              {/each}
            </select>
          </span>
          <span class="select-wrap year-select">
            <select
              class="select"
              aria-label={t("calendar.yearSelect")}
              bind:value={viewYear}
            >
              {#each years as year (year)}
                <option value={year}>{year}</option>
              {/each}
            </select>
          </span>
        </span>
        <button
          type="button"
          class="nav"
          aria-label={t("calendar.next")}
          onclick={() => shift(1)}
        >
          ›
        </button>
      </header>

      <div class="weekdays" aria-hidden="true">
        {#each weekdays as label (label)}
          <span>{label}</span>
        {/each}
      </div>

      <div class="grid">
        {#each cells as cell, index (index)}
          {#if cell}
            <button
              type="button"
              class="day"
              class:selected={cell.iso === value}
              class:today={cell.iso === todayIso()}
              disabled={cell.iso > todayIso()}
              aria-pressed={cell.iso === value}
              onclick={() => choose(cell.iso)}
            >
              {cell.day}
            </button>
          {:else}
            <span class="day day-empty"></span>
          {/if}
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .date-field {
    position: relative;
  }

  .date-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .date-input {
    max-width: 160px;
    font: inherit;
  }

  .calendar-toggle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    color: var(--action-blue);
    border: 1px solid var(--border);
    border-radius: var(--radius-input);
    background: var(--white);
    transition:
      border-color 120ms ease,
      color 120ms ease;
  }

  .calendar-toggle:hover {
    border-color: var(--action-blue);
  }

  .calendar-toggle svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }

  .calendar {
    position: fixed;
    z-index: 40;
    width: 268px;
    max-height: 100vh;
    overflow-y: auto;
    padding: 12px;
    background: var(--white);
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
  }

  .calendar-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;
    margin-bottom: 8px;
  }

  .calendar-selects {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
    flex: 1;
  }

  .select-wrap {
    position: relative;
    display: inline-flex;
    min-width: 0;
  }

  .select-wrap::after {
    content: "▾";
    position: absolute;
    top: 50%;
    right: 8px;
    font-size: 10px;
    line-height: 1;
    color: var(--ink-secondary);
    pointer-events: none;
    transform: translateY(-50%);
  }

  .month-select {
    flex: 1 1 auto;
  }

  .year-select {
    flex: 0 0 auto;
  }

  .select {
    min-width: 0;
    height: 28px;
    padding: 0 22px 0 6px;
    font: inherit;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--ink);
    background: var(--white);
    border: 1px solid transparent;
    border-radius: var(--radius-input);
    appearance: none;
    cursor: pointer;
  }

  .select:hover {
    border-color: var(--border);
  }

  .select:focus-visible {
    outline: 2px solid var(--focus-blue);
    outline-offset: 1px;
  }

  .nav {
    width: 28px;
    height: 28px;
    font-size: 16px;
    line-height: 1;
    color: var(--ink-secondary);
    border-radius: var(--radius-pill);
  }

  .nav:hover {
    color: var(--action-blue);
    background: var(--surface-muted);
  }

  .weekdays,
  .grid {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 2px;
  }

  .weekdays {
    margin-bottom: 4px;
    font-size: 12px;
    text-align: center;
    color: var(--ink-secondary);
  }

  .day {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 32px;
    font-size: 14px;
    color: var(--ink);
    border: 1px solid transparent;
    border-radius: var(--radius-input);
  }

  .day:hover:not(:disabled) {
    background: var(--surface-muted);
  }

  .day.today {
    font-weight: 600;
  }

  .day.selected {
    color: var(--focus-blue);
    border-color: var(--focus-blue);
    font-weight: 600;
  }

  .day:disabled {
    color: var(--ink-tertiary);
    cursor: default;
    opacity: 0.45;
  }

  .day-empty {
    pointer-events: none;
  }
</style>
