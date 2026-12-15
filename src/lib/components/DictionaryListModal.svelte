<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { foldKey } from "../sort";
  import DictionaryRows from "./DictionaryRows.svelte";
  import type { DictionaryRowView } from "../dictionaryRow";

  interface Props {
    /** Префикс для `id` заголовка: превью занимает `${kind}-title`, окно — `${kind}-modal-title`. */
    kind: string;
    title: string;
    rows: DictionaryRowView[];
    nameLabel: string;
    loading: boolean;
    emptyText: string;
    /** Пробрасывается в таблицу: текст ошибки пустого имени зависит от справочника. */
    emptyError: string;
    /** `false`, пока поверх окна открыт диалог подтверждения: `Esc` его не закрывает. */
    closeOnEscape: boolean;
    onSave: (id: number, name: string) => Promise<void>;
    onDelete: (row: DictionaryRowView) => void;
    onClose: () => void;
  }

  let {
    kind,
    title,
    rows,
    nameLabel,
    loading,
    emptyText,
    emptyError,
    closeOnEscape,
    onSave,
    onDelete,
    onClose,
  }: Props = $props();

  let dialog = $state<HTMLDivElement | null>(null);
  let searchInput = $state<HTMLInputElement | null>(null);
  let query = $state("");

  // Фильтр по уже загруженным строкам: без запроса в бэкенд и без пересортировки,
  // поэтому классы остаются в порядке 7А, 7Б, 8А, а первая помощь — по дате.
  const filtered = $derived.by(() => {
    const key = foldKey(query);
    if (!key) {
      return rows;
    }
    return rows.filter((row) => foldKey(row.name).includes(key));
  });

  const searchMissed = $derived(query.trim() !== "" && filtered.length === 0);

  // Оператор открывает окно, чтобы найти запись, поэтому фокус сразу в поиске.
  $effect(() => {
    searchInput?.focus();
  });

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

  function trapTab(event: KeyboardEvent) {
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

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      if (!closeOnEscape) {
        return;
      }
      event.preventDefault();
      onClose();
      return;
    }
    trapTab(event);
  }

  function handleBackdropClick(event: MouseEvent) {
    if (event.target === event.currentTarget) {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="overlay" role="presentation" onclick={handleBackdropClick}>
  <div
    class="modal list"
    role="dialog"
    aria-modal="true"
    aria-labelledby={`${kind}-modal-title`}
    bind:this={dialog}
  >
    <header class="list-head">
      <div class="list-titles">
        <h2 id={`${kind}-modal-title`}>{title}</h2>
        <p class="list-subtitle">{t("dict.total", { count: rows.length })}</p>
      </div>
      <button
        type="button"
        class="list-close"
        aria-label={t("common.close")}
        onclick={onClose}
      >
        ×
      </button>
    </header>

    <input
      class="input list-search"
      type="text"
      aria-label={t("dict.searchPlaceholder")}
      placeholder={t("dict.searchPlaceholder")}
      bind:value={query}
      bind:this={searchInput}
    />

    <div class="list-scroll">
      {#if searchMissed}
        <p class="empty-note">{t("dict.searchEmpty")}</p>
      {:else}
        <DictionaryRows
          rows={filtered}
          {nameLabel}
          {loading}
          {emptyText}
          {emptyError}
          {onSave}
          {onDelete}
        />
      {/if}
    </div>
  </div>
</div>

<style>
  .list {
    display: flex;
    flex-direction: column;
    width: min(720px, 100%);
    max-height: min(720px, calc(100vh - 48px));
    padding: 22px 24px 18px;
  }

  .list-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
  }

  .list-titles h2 {
    margin-bottom: 4px;
  }

  .list-subtitle {
    font-size: 13px;
    color: var(--ink-secondary);
  }

  .list-close {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
    font-size: 20px;
    line-height: 1;
    color: var(--ink-secondary);
  }

  .list-close:hover {
    background: var(--surface-muted);
    color: var(--ink);
  }

  .list-search {
    min-height: 38px;
    font-size: 15px;
  }

  .list-scroll {
    flex: 1;
    min-height: 0;
    margin-top: 12px;
    overflow-y: auto;
    border-top: 1px solid var(--border);
  }

  /* Шапка таблицы закрепляется внутри прокручиваемого тела окна. */
  .list-scroll :global(th) {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--white);
  }
</style>
