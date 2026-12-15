<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import DispensingModal from "../components/DispensingModal.svelte";
  import {
    deleteDispensing,
    listDispensings,
    type DispensingRecord,
  } from "../api";
  import { formatIssuedDisplay } from "../dates";
  import { formatTemperature as formatTemperatureValue, t } from "../i18n/index.svelte";

  interface Props {
    visible: boolean;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { visible, onToast }: Props = $props();

  const PAGE_SIZE = 100;

  let records = $state<DispensingRecord[]>([]);
  let total = $state(0);
  let search = $state("");
  let onlySentHome = $state(false);
  let loading = $state(false);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  let modalMode = $state<"create" | "edit" | null>(null);
  let modalRecord = $state<DispensingRecord | undefined>(undefined);
  let deleting = $state<DispensingRecord | null>(null);
  let deleteBusy = $state(false);

  let addButton = $state<HTMLButtonElement | null>(null);

  $effect(() => {
    if (!visible) return;
    untrack(() => void load(true));
  });

  async function load(reset: boolean) {
    loading = true;
    try {
      const offset = reset ? 0 : records.length;
      const response = await listDispensings({
        search: search.trim() || undefined,
        sent_home: onlySentHome ? true : undefined,
        limit: PAGE_SIZE,
        offset,
      });
      records = reset ? response.items : [...records, ...response.items];
      total = response.total;
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  function handleSearch(event: Event) {
    search = (event.currentTarget as HTMLInputElement).value;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => void load(true), 250);
  }

  function openCreate() {
    modalRecord = undefined;
    modalMode = "create";
  }

  function openEdit(record: DispensingRecord) {
    modalRecord = record;
    modalMode = "edit";
  }

  function closeModal() {
    modalMode = null;
    modalRecord = undefined;
  }

  async function handleSaved() {
    closeModal();
    addButton?.focus();
    await load(true);
  }

  function formatTemperature(value: number | null): string {
    if (value === null) return "";
    return formatTemperatureValue(value);
  }

  async function confirmDelete() {
    if (!deleting || deleteBusy) return;
    deleteBusy = true;
    try {
      await deleteDispensing(deleting.id);
      deleting = null;
      onToast(t("journal.deleted"), "success");
      await load(true);
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      deleteBusy = false;
    }
  }
</script>

<div class="page">
  <section class="journal" aria-labelledby="journal-title">
    <div class="journal-head">
      <div class="journal-title">
        <h2 id="journal-title">{t("journal.title")}</h2>
        <p class="muted">{t("journal.total", { count: total })}</p>
      </div>
      <div class="journal-filters">
        <label class="checkbox">
          <input type="checkbox" bind:checked={onlySentHome} onchange={() => void load(true)} />
          <span class="checkbox-text">
            <span class="glyph" aria-hidden="true">🏠</span>
            {t("journal.onlySentHome")}
          </span>
        </label>
        <div class="search-field">
          <label class="visually-hidden" for="journal-search">{t("journal.searchAria")}</label>
          <span class="search-icon glyph" aria-hidden="true">🔍</span>
          <input
            id="journal-search"
            class="input"
            type="search"
            placeholder={t("journal.searchPlaceholder")}
            value={search}
            oninput={handleSearch}
          />
        </div>
        <button
          type="button"
          class="btn btn-primary"
          bind:this={addButton}
          onclick={openCreate}
        >
          {t("journal.add")}
        </button>
      </div>
    </div>

    <div class="card table-card">
      <div class="table-scroll">
        <table class="table journal-table">
          <colgroup>
            <col style="width: 150px" />
            <col style="width: 160px" />
            <col style="width: 60px" />
            <col />
            <col style="width: 80px" />
            <col />
            <col />
            <col style="width: 110px" />
            <col style="width: 56px" />
            <col style="width: 88px" />
          </colgroup>
          <thead>
            <tr>
              <th>{t("journal.colDateTime")}</th>
              <th>{t("journal.colFullName")}</th>
              <th>{t("journal.colGrade")}</th>
              <th>{t("journal.colMedications")}</th>
              <th class="numeric">{t("journal.colTemperature")}</th>
              <th>{t("journal.colFirstAid")}</th>
              <th>{t("journal.colDiagnosis")}</th>
              <th>{t("journal.colNote")}</th>
              <th>{t("journal.colHome")}</th>
              <th><span class="visually-hidden">{t("common.actions")}</span></th>
            </tr>
          </thead>
          <tbody>
            {#each records as record (record.id)}
              <tr>
                <td class="nowrap">{formatIssuedDisplay(record.issued_at)}</td>
                <td class="clamp" title={record.full_name}>{record.full_name}</td>
                <td>{record.grade_name}</td>
                <td>
                  <div class="chips">
                    {#each record.medications as line (line.medication_id)}
                      <span class="chip" title={`${line.name} × ${line.quantity}`}>{line.name} × {line.quantity}</span>
                    {/each}
                  </div>
                </td>
                <td class="numeric">{formatTemperature(record.temperature)}</td>
                <td>
                  {#if record.first_aid.length > 0}
                    <div class="chips">
                      {#each record.first_aid as value (value)}
                        <span class="chip" title={value}>{value}</span>
                      {/each}
                    </div>
                  {/if}
                </td>
                <td class="clamp" title={record.diagnosis_name ?? ""}>{record.diagnosis_name ?? "—"}</td>
                <td class="clamp" title={record.note_name ?? ""}>{record.note_name ?? ""}</td>
                <td class="home-cell">
                  {#if record.sent_home}
                    <span
                      class="glyph-mark"
                      role="img"
                      aria-label={t("journal.colHome")}
                      title={t("journal.colHome")}
                    >
                      <span class="glyph" aria-hidden="true">🏠</span>
                    </span>
                  {/if}
                </td>
                <td class="actions">
                  <div class="row-actions">
                    <button
                      type="button"
                      class="btn-icon"
                      aria-label={t("common.edit")}
                      title={t("common.edit")}
                      onclick={() => openEdit(record)}
                    >
                      <span class="glyph" aria-hidden="true">✏️</span>
                    </button>
                    <button
                      type="button"
                      class="btn-icon"
                      aria-label={t("common.delete")}
                      title={t("common.delete")}
                      onclick={() => (deleting = record)}
                    >
                      <span class="glyph" aria-hidden="true">🗑️</span>
                    </button>
                  </div>
                </td>
              </tr>
            {:else}
              <tr>
                <td colspan="10" class="empty-note">
                  {loading ? t("common.loading") : search || onlySentHome ? t("journal.emptySearch") : t("journal.empty")}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>

    {#if records.length < total}
      <div class="more-row">
        <button type="button" class="btn btn-secondary" disabled={loading} onclick={() => void load(false)}>
          {loading ? t("common.loading") : t("journal.loadMore")}
        </button>
      </div>
    {/if}
  </section>
</div>

{#if modalMode}
  <DispensingModal
    mode={modalMode}
    record={modalRecord}
    onClose={closeModal}
    onSaved={handleSaved}
    {onToast}
  />
{/if}

{#if deleting}
  <div class="overlay" role="presentation">
    <div class="modal card confirm" role="dialog" aria-modal="true" aria-labelledby="delete-title">
      <h2 id="delete-title">{t("journal.deleteTitle")}</h2>
      <p class="muted">
        {deleting.full_name} — {deleting.medications.map((line) => `${line.name} × ${line.quantity}`).join(", ")},
        {t("journal.deleteBody", { date: formatIssuedDisplay(deleting.issued_at) })}
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (deleting = null)}>{t("common.cancel")}</button>
        <button type="button" class="btn btn-danger" disabled={deleteBusy} onclick={() => void confirmDelete()}>
          {deleteBusy ? t("common.deleting") : t("common.delete")}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .journal {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .journal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .journal-title h2 {
    margin-bottom: 2px;
  }

  .journal-filters {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: nowrap;
  }

  @media (max-width: 1100px) {
    .journal-filters {
      flex-wrap: wrap;
    }
  }

  .checkbox {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    color: var(--ink-secondary);
    cursor: pointer;
    white-space: nowrap;
  }

  .checkbox input {
    width: 16px;
    height: 16px;
    accent-color: var(--action-blue);
    cursor: pointer;
  }

  .checkbox-text {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  /* Общий слот меток: фиксированная ширина держит раскладку при смене эмодзи на SVG. */
  .glyph {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    font-size: 14px;
    line-height: 1;
  }

  .search-field {
    position: relative;
    flex: 0 0 360px;
    width: 360px;
  }

  .search-icon {
    position: absolute;
    top: 50%;
    left: 12px;
    transform: translateY(-50%);
    pointer-events: none;
  }

  .search-field .input {
    min-height: 36px;
    padding: 6px 14px 6px 38px;
  }

  /* Нативное увеличительное стекло WebKit дублировало бы нашу метку; кнопка очистки остаётся. */
  .search-field .input::-webkit-search-decoration {
    -webkit-appearance: none;
    appearance: none;
  }

  /* `overflow: clip` не создаёт контейнер прокрутки: иначе `position: sticky` у шапки
     не к чему крепиться. Горизонтальная прокрутка нужна только там, где таблица
     не помещается: 1090 + 66 (отступы и рамка карточки) = 1156. */
  .table-scroll {
    overflow: clip;
  }

  @media (max-width: 1155px) {
    .table-scroll {
      overflow-x: auto;
    }
  }

  .journal-table {
    table-layout: fixed;
    min-width: 1090px;
  }

  /* Шапка закрепляется под чёрной верхней панелью: 44px — её высота.
     Свёрнутые границы на sticky-ячейках не рисуются, поэтому линия — через shadow. */
  .journal-table th {
    position: sticky;
    top: 44px;
    z-index: 1;
    padding: 12px 16px;
    background: var(--surface-muted);
    border-bottom: 0;
    box-shadow: inset 0 -1px 0 var(--border);
  }

  .journal-table thead th:first-child {
    border-top-left-radius: calc(var(--radius-card) - 1px);
  }

  .journal-table thead th:last-child {
    border-top-right-radius: calc(var(--radius-card) - 1px);
  }

  .journal-table tbody tr:last-child td:first-child {
    border-bottom-left-radius: calc(var(--radius-card) - 1px);
  }

  .journal-table tbody tr:last-child td:last-child {
    border-bottom-right-radius: calc(var(--radius-card) - 1px);
  }

  .journal-table td {
    padding: 12px 16px;
    vertical-align: top;
  }

  .clamp {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .chip {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    font-size: 12px;
    /* Переносится целый чип, а не название внутри него. */
    white-space: nowrap;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .home-cell {
    line-height: 1;
  }

  .glyph-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
  }

  .nowrap {
    white-space: nowrap;
  }

  /* flex — только на внутренней обёртке: `display: flex` на `td` выкидывает
     ячейку из табличного ряда, и её граница съезжает относительно строки. */
  .row-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  /* Кнопки-действия: 28px, чтобы строка не тянулась за пилюлей. */
  .btn-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: var(--radius-pill);
    background: transparent;
    transition:
      background-color 120ms ease,
      transform 120ms ease;
  }

  .btn-icon:hover:not(:disabled) {
    background: var(--surface-muted);
  }

  .btn-icon:active:not(:disabled) {
    transform: scale(0.95);
  }

  .btn-icon:focus-visible {
    outline: none;
    background: var(--surface-muted);
    box-shadow:
      0 0 0 1.5px var(--focus-blue),
      0 0 0 4px rgba(0, 113, 227, 0.14);
  }

  .more-row {
    display: flex;
    justify-content: center;
  }

  .modal {
    width: min(560px, 100%);
  }
</style>
