<script lang="ts">
  import { tick } from "svelte";
  import { maskTimeDigits, parseTimeHm } from "../dates";
  import { floating } from "../floating";
  import { t } from "../i18n/index.svelte";

  interface Props {
    id?: string;
    /** Значение в формате `ЧЧ:ММ`. */
    value: string;
    invalid?: boolean;
    ariaLabel: string;
    onSelect: (value: string) => void;
  }

  let { id, value, invalid = false, ariaLabel, onSelect }: Props = $props();

  const HOURS = Array.from({ length: 24 }, (_, index) =>
    String(index).padStart(2, "0"),
  );
  const MINUTES = Array.from({ length: 60 }, (_, index) =>
    String(index).padStart(2, "0"),
  );

  /** Полный ввод: два знака часов и два знака минут. */
  const COMPLETE = /^\d{2}:\d{2}$/;

  let open = $state(false);
  let draft = $state("");
  let root: HTMLDivElement | undefined = $state();
  let picker: HTMLDivElement | undefined = $state();

  // Внешнее значение (в том числе кнопка «Сейчас») приводит поле к виду `ЧЧ:ММ`.
  // Эффект читает только `value`, поэтому незавершённый набор не затирается.
  $effect(() => {
    draft = value;
  });

  let selectedHours = $derived(value.slice(0, 2));
  let selectedMinutes = $derived(value.slice(3, 5));

  function readValue(event: Event): string {
    return (event.currentTarget as HTMLInputElement).value;
  }

  function onInput(event: Event) {
    // Маска только форматирует: правила времени остаются в `combineDateTime`.
    const masked = maskTimeDigits(readValue(event));
    draft = masked;
    // Недопустимый полный ввод тоже уходит наверх — иначе форма сохранила бы
    // прежнее значение вместо ошибки ввода.
    if (COMPLETE.test(masked)) onSelect(masked);
  }

  function onBlur() {
    // Поле осело: наверх уходит ровно то, что видно — нормализованное или
    // недопустимое (последнее отклонит `combineDateTime`).
    draft = parseTimeHm(draft) ?? draft;
    onSelect(draft);
  }

  async function toggle() {
    if (open) {
      open = false;
      return;
    }
    open = true;
    await tick();
    picker?.querySelector(".cell-selected")?.scrollIntoView?.({ block: "nearest" });
  }

  function chooseHour(hour: string) {
    onSelect(`${hour}:${selectedMinutes || "00"}`);
  }

  function chooseMinute(minute: string) {
    onSelect(`${selectedHours || "00"}:${minute}`);
    open = false;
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

<div class="time-field" bind:this={root}>
  <div class="time-row">
    <input
      {id}
      class="input time-input"
      type="text"
      inputmode="numeric"
      autocomplete="off"
      value={draft}
      aria-label={ariaLabel}
      aria-invalid={invalid}
      oninput={onInput}
      onblur={onBlur}
    />
    <button
      type="button"
      class="clock-toggle"
      aria-label={t("time.pick")}
      aria-expanded={open}
      onclick={toggle}
    >
      <svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">
        <circle cx="8" cy="8" r="5.5" />
        <path d="M8 5v3.2l2 1.2" />
      </svg>
    </button>
  </div>

  {#if open}
    <div
      class="picker"
      role="dialog"
      aria-label={t("time.pick")}
      bind:this={picker}
      use:floating={{ anchor: root, gap: 8 }}
    >
      <ul class="column" aria-label={t("time.hours")}>
        {#each HOURS as hour (hour)}
          <li>
            <button
              type="button"
              class="cell"
              class:cell-selected={hour === selectedHours}
              aria-pressed={hour === selectedHours}
              onclick={() => chooseHour(hour)}
            >
              {hour}
            </button>
          </li>
        {/each}
      </ul>

      <ul class="column" aria-label={t("time.minutes")}>
        {#each MINUTES as minute (minute)}
          <li>
            <button
              type="button"
              class="cell"
              class:cell-selected={minute === selectedMinutes}
              aria-pressed={minute === selectedMinutes}
              onclick={() => chooseMinute(minute)}
            >
              {minute}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style>
  .time-field {
    position: relative;
  }

  .time-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .time-input {
    max-width: 110px;
    font: inherit;
  }

  .clock-toggle {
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

  .clock-toggle:hover {
    border-color: var(--action-blue);
  }

  .clock-toggle svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }

  .picker {
    position: fixed;
    z-index: 40;
    display: flex;
    gap: 4px;
    width: 168px;
    max-height: 100vh;
    overflow-y: auto;
    padding: 8px;
    background: var(--white);
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
  }

  .column {
    display: flex;
    flex: 1;
    flex-direction: column;
    max-height: 220px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  .cell {
    width: 100%;
    height: 32px;
    font-size: 14px;
    color: var(--ink);
    border: 1px solid transparent;
    border-radius: var(--radius-input);
  }

  .cell:hover {
    background: var(--surface-muted);
  }

  .cell-selected {
    color: var(--focus-blue);
    border-color: var(--focus-blue);
    font-weight: 600;
  }
</style>
