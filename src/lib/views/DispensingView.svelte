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
    if (value === null) return "—";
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
          <span>{t("journal.onlySentHome")}</span>
        </label>
        <div class="search-field">
          <label class="visually-hidden" for="journal-search">{t("journal.searchAria")}</label>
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
            <col style="width: 126px" />
            <col style="width: 58px" />
            <col style="width: 128px" />
            <col style="width: 88px" />
            <col style="width: 138px" />
            <col style="width: 102px" />
            <col style="width: 92px" />
            <col style="width: 74px" />
            <col style="width: 176px" />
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
                      <span class="chip">{line.name} × {line.quantity}</span>
                    {/each}
                  </div>
                </td>
                <td class="numeric">{formatTemperature(record.temperature)}</td>
                <td>
                  {#if record.first_aid.length > 0}
                    <div class="chips">
                      {#each record.first_aid as value (value)}
                        <span class="chip">{value}</span>
                      {/each}
                    </div>
                  {:else}
                    <span class="empty-value">—</span>
                  {/if}
                </td>
                <td class="clamp" title={record.diagnosis_name ?? ""}>{record.diagnosis_name ?? "—"}</td>
                <td class="clamp" title={record.note_name ?? ""}>{record.note_name ?? "—"}</td>
                <td>{#if record.sent_home}<span class="pill-home">{t("journal.colHome")}</span>{/if}</td>
                <td class="actions">
                  <button type="button" class="btn btn-sm btn-secondary" onclick={() => openEdit(record)}>
                    {t("common.rename")}
                  </button>
                  <button type="button" class="btn btn-sm btn-link-danger" onclick={() => (deleting = record)}>
                    {t("common.delete")}
                  </button>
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
    gap: 20px;
  }

  .journal {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .journal-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 20px;
    flex-wrap: wrap;
  }

  .journal-title h2 {
    margin-bottom: 2px;
  }

  .journal-filters {
    display: flex;
    align-items: center;
    gap: 14px;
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

  .search-field {
    flex: 0 0 360px;
    width: 360px;
  }

  .table-card {
    overflow: hidden;
  }

  .table-scroll {
    overflow-x: auto;
  }

  .journal-table {
    table-layout: fixed;
    min-width: 1110px;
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
    white-space: normal;
    overflow-wrap: break-word;
  }

  .pill-home {
    padding: 2px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }

  .empty-value {
    color: var(--ink-tertiary);
  }

  .nowrap {
    white-space: nowrap;
  }

  .more-row {
    display: flex;
    justify-content: center;
  }

  .modal {
    width: min(560px, 100%);
  }
</style>
