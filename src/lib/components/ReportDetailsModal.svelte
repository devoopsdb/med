<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { formatNumber } from "../i18n/index.svelte";
  // Презентационный компонент: данные приходят готовыми строками, запросов
  // и состояния отчёта здесь нет — источник остаётся в ReportsView.
  interface Column {
    key: string;
    label: string;
    numeric?: boolean;
  }

  interface Props {
    title: string;
    subtitle: string;
    columns: Column[];
    rows: Array<Record<string, string | number>>;
    onClose: () => void;
  }

  let { title, subtitle, columns, rows, onClose }: Props = $props();

  let dialog = $state<HTMLDivElement | null>(null);
  let closeButton = $state<HTMLButtonElement | null>(null);

  /** Фокусируемые элементы окна — по ним ограничивается переход по `Tab`. */
  function focusables(): HTMLElement[] {
    if (!dialog) {
      return [];
    }
    return Array.from(
      dialog.querySelectorAll<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    );
  }

  // Фокус входит в окно при открытии: иначе `Tab` продолжает обход страницы за ним.
  $effect(() => {
    closeButton?.focus();
  });

  function handleDialogKeydown(event: KeyboardEvent) {
    if (event.key !== "Tab") {
      return;
    }
    const items = focusables();
    if (items.length === 0) {
      return;
    }
    const first = items[0];
    const last = items[items.length - 1];
    const active = document.activeElement as HTMLElement | null;
    if (event.shiftKey && (active === first || !dialog?.contains(active))) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && (active === last || !dialog?.contains(active))) {
      event.preventDefault();
      first.focus();
    }
  }

  const firstTextKey = $derived(columns.find((column) => !column.numeric)?.key ?? "");

  function total(key: string): number {
    return rows.reduce((sum, row) => sum + Number(row[key] ?? 0), 0);
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
      return;
    }
    // Окно модальное, поэтому `Tab` перехватывается на уровне окна: так
    // внутри диалога не нужен лишний tab-stop.
    handleDialogKeydown(event);
  }

  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div
  class="overlay"
  role="presentation"
  onclick={handleBackdropClick}
  onkeydown={(event) => {
    if (event.key === "Escape") onClose();
  }}
>
  <div
    class="modal details"
    role="dialog"
    aria-modal="true"
    aria-labelledby="report-details-title"
    bind:this={dialog}
  >
    <header class="details-head">
      <div class="details-titles">
        <h2 id="report-details-title">{title}</h2>
        <p class="details-subtitle">{subtitle}</p>
      </div>
      <button
        type="button"
        class="details-close"
        aria-label={t("common.close")}
        onclick={onClose}
        bind:this={closeButton}
      >×</button>
    </header>

    <div class="details-scroll">
      <table class="details-table">
        <thead>
          <tr>
            <th class="numeric">№</th>
            {#each columns as column (column.key)}
              <th class:numeric={column.numeric}>{column.label}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each rows as row, index (index)}
            <tr>
              <td class="numeric">{index + 1}</td>
              {#each columns as column (column.key)}
                <td class:numeric={column.numeric}>{row[column.key]}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
        <tfoot>
          <tr>
            <td class="numeric"></td>
            {#each columns as column (column.key)}
              <td class:numeric={column.numeric}>
                {#if column.numeric}
                  {formatNumber(total(column.key))}
                {:else if column.key === firstTextKey}
                  {t("common.total")}
                {/if}
              </td>
            {/each}
          </tr>
        </tfoot>
      </table>
    </div>

    <div class="modal-actions">
      <button type="button" class="btn btn-secondary" onclick={onClose}>{t("common.close")}</button>
    </div>
  </div>
</div>

<style>
  .details {
    display: flex;
    flex-direction: column;
    width: min(720px, 100%);
    max-height: min(720px, calc(100vh - 48px));
    padding: 22px 24px 18px;
  }

  .details-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 14px;
  }

  .details-titles h2 {
    margin-bottom: 4px;
  }

  .details-subtitle {
    font-size: 13px;
    color: var(--ink-secondary);
  }

  .details-close {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
    font-size: 20px;
    line-height: 1;
    color: var(--ink-secondary);
  }

  .details-close:hover {
    background: var(--surface-muted);
    color: var(--ink);
  }

  .details-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    border-top: 1px solid var(--border);
  }

  .details-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  .details-table th,
  .details-table td {
    padding: 8px 10px;
    text-align: left;
    border-bottom: 1px solid var(--border);
    vertical-align: middle;
  }

  .details-table th {
    position: sticky;
    top: 0;
    background: var(--white);
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-secondary);
  }

  .details-table .numeric {
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .details-table tfoot td {
    border-bottom: none;
    font-weight: 600;
    color: var(--ink);
  }
</style>
