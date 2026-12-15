<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { untrack } from "svelte";
  import DictionaryListModal from "./DictionaryListModal.svelte";
  import DictionaryRows from "./DictionaryRows.svelte";
  import type { DictionaryRowView } from "../dictionaryRow";
  import {
    deleteDictionaryEntry,
    listDictionary,
    renameDictionaryEntry,
    type DictKind,
    type DictionaryRow,
  } from "../api";

  interface Props {
    kind: DictKind;
    title: string;
    hint: string;
    emptyText: string;
    visible: boolean;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { kind, title, hint, emptyText, visible, onToast }: Props = $props();

  /** Сколько строк карточка показывает до кнопки «Показать все». */
  const PREVIEW_LIMIT = 5;

  let rows = $state<DictionaryRow[]>([]);
  let loading = $state(false);
  let deleting = $state<DictionaryRowView | null>(null);
  let busy = $state(false);
  let listOpen = $state(false);

  // Таблица и окно работают с общей формой строки, поэтому обе видят один и тот
  // же порядок: `list_dict_rows_core` уже отсортировал его на бэкенде.
  const rowsView = $derived<DictionaryRowView[]>(
    rows.map((row) => ({ id: row.id, name: row.name })),
  );
  const preview = $derived(rowsView.slice(0, PREVIEW_LIMIT));
  const hasMore = $derived(rowsView.length > PREVIEW_LIMIT);

  $effect(() => {
    if (!visible) return;
    untrack(() => void reload());
  });

  async function reload() {
    loading = true;
    try {
      rows = await listDictionary(kind);
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  /** Отказ бэкенда пробрасывается в таблицу: она показывает его в строке правки. */
  async function saveRow(id: number, name: string) {
    await renameDictionaryEntry(kind, id, name);
    onToast(t("dict.updated"), "success");
    await reload();
  }

  function startDelete(row: DictionaryRowView) {
    deleting = row;
  }

  async function confirmDelete() {
    if (!deleting || busy) return;
    busy = true;
    try {
      await deleteDictionaryEntry(kind, deleting.id);
      deleting = null;
      onToast(t("dict.deleted"), "success");
      await reload();
    } catch (error) {
      deleting = null;
      onToast(String(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

<section class="card section-card" aria-labelledby={`${kind}-title`}>
  <header class="section-head">
    <div class="section-title">
      <h2 id={`${kind}-title`}>{title}</h2>
      <span class="muted">{t("dict.total", { count: rows.length })}</span>
    </div>
    <p class="muted section-hint">{hint}</p>
  </header>

  <DictionaryRows
    rows={preview}
    nameLabel={t("dict.colValue")}
    {loading}
    {emptyText}
    emptyError={t("dict.errEmpty")}
    onSave={saveRow}
    onDelete={startDelete}
  />

  {#if hasMore}
    <div class="card-foot">
      <button type="button" class="btn btn-secondary" onclick={() => (listOpen = true)}>
        {t("dict.showAll")}
      </button>
    </div>
  {/if}
</section>

{#if listOpen}
  <DictionaryListModal
    {kind}
    {title}
    rows={rowsView}
    nameLabel={t("dict.colValue")}
    {loading}
    {emptyText}
    emptyError={t("dict.errEmpty")}
    closeOnEscape={deleting === null}
    onSave={saveRow}
    onDelete={startDelete}
    onClose={() => (listOpen = false)}
  />
{/if}

{#if deleting}
  <div class="overlay" role="presentation">
    <div class="modal card" role="dialog" aria-modal="true" aria-labelledby={`delete-${kind}-title`}>
      <h2 id={`delete-${kind}-title`}>{t("dict.deleteValueTitle")}</h2>
      <p class="muted">
        {t("dict.deleteValueBody", { name: deleting.name })}
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (deleting = null)}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          disabled={busy}
          onclick={() => void confirmDelete()}
        >
          {busy ? t("common.deleting") : t("common.delete")}
        </button>
      </div>
    </div>
  </div>
{/if}
