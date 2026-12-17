<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import StudentCardForm from "../components/StudentCardForm.svelte";
  import StudentVisitHistoryModal from "../components/StudentVisitHistoryModal.svelte";
  import { listStudentCards, type StudentCard, type StudentVaccination } from "../api";
  import { formatDisplayDate } from "../dates";
  import { formatAge, t } from "../i18n/index.svelte";

  interface Props {
    visible: boolean;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { visible, onToast }: Props = $props();

  let cards = $state<StudentCard[]>([]);
  let search = $state("");
  let listLoading = $state(false);
  let formMode = $state<"create" | "edit" | null>(null);
  let editingCard = $state<StudentCard | null>(null);
  let visitsCard = $state<StudentCard | null>(null);
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!visible) return;
    untrack(() => void reloadCards());
  });

  async function reloadCards() {
    listLoading = true;
    try {
      cards = await listStudentCards(search.trim() || undefined);
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      listLoading = false;
    }
  }

  function handleSearch(event: Event) {
    search = (event.currentTarget as HTMLInputElement).value;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => void reloadCards(), 250);
  }

  function openCreate() {
    editingCard = null;
    formMode = "create";
  }

  function openEdit(card: StudentCard) {
    editingCard = card;
    formMode = "edit";
  }

  function closeForm() {
    formMode = null;
    editingCard = null;
  }

  async function handleSaved() {
    closeForm();
    await reloadCards();
  }

  function vaccinationLabel(vaccination: StudentVaccination): string {
    return vaccination.performed_on
      ? `${vaccination.name} — ${formatDisplayDate(vaccination.performed_on)}`
      : vaccination.name;
  }
</script>

<div class="page">
  <section class="journal" aria-labelledby="cards-title">
    <div class="journal-head">
      <div class="journal-title">
        <h2 id="cards-title">{t("card.tableTitle")}</h2>
        <p class="muted">{t("card.totalStudents", { count: cards.length })}</p>
      </div>
      <div class="journal-filters">
        <div class="search-field">
          <label class="visually-hidden" for="cards-search">{t("card.searchAria")}</label>
          <span class="search-icon glyph" aria-hidden="true">🔍</span>
          <input
            id="cards-search"
            class="input"
            type="search"
            placeholder={t("card.searchPlaceholder")}
            value={search}
            oninput={handleSearch}
          />
        </div>
        <button type="button" class="btn btn-primary" onclick={openCreate}>
          {t("card.addStudent")}
        </button>
      </div>
    </div>

    <div class="card table-card">
      <div class="table-scroll">
        <table class="table cards-table">
          <colgroup>
            <col style="width: 150px" />
            <col style="width: 105px" />
            <col style="width: 85px" />
            <col style="width: 60px" />
            <col />
            <col />
            <col />
            <col />
            <col style="width: 88px" />
          </colgroup>
          <thead>
            <tr>
              <th>{t("journal.colFullName")}</th>
              <th>{t("field.birthDate")}</th>
              <th>{t("card.age")}</th>
              <th>{t("field.grade")}</th>
              <th>{t("card.illnesses")}</th>
              <th>{t("card.allergies")}</th>
              <th>{t("card.vaccinations")}</th>
              <th>{t("field.comment")}</th>
              <th><span class="visually-hidden">{t("common.actions")}</span></th>
            </tr>
          </thead>
          <tbody>
            {#each cards as card (card.student_id)}
              <tr>
                <td class="clamp" title={card.full_name}>{card.full_name}</td>
                <td class="nowrap">
                  {card.birth_date ? formatDisplayDate(card.birth_date) : t("card.emptyValue")}
                </td>
                <td class="nowrap">{formatAge(card.birth_date) || t("card.emptyValue")}</td>
                <td>{card.grade_name ?? t("card.emptyValue")}</td>
                <td>
                  <div class="chips">
                    {#each card.illnesses as value (value)}
                      <span class="chip" title={value}>{value}</span>
                    {:else}
                      <span class="empty-cell">{t("card.emptyValue")}</span>
                    {/each}
                  </div>
                </td>
                <td>
                  <div class="chips">
                    {#each card.allergies as value (value)}
                      <span class="chip" title={value}>{value}</span>
                    {:else}
                      <span class="empty-cell">{t("card.emptyValue")}</span>
                    {/each}
                  </div>
                </td>
                <td>
                  <div class="chips">
                    {#each card.vaccinations as vaccination, index (index)}
                      <span class="chip" title={vaccination.name}>
                        {vaccinationLabel(vaccination)}
                      </span>
                    {:else}
                      <span class="empty-cell">{t("card.emptyValue")}</span>
                    {/each}
                  </div>
                </td>
                <td title={card.comment ?? ""}>
                  <div class="comment-clamp">{card.comment ?? t("card.emptyValue")}</div>
                </td>
                <td class="actions">
                  <div class="row-actions">
                    <button
                      type="button"
                      class="btn-icon"
                      aria-label={t("card.visitsTitle")}
                      title={t("card.visitsTitle")}
                      onclick={() => (visitsCard = card)}
                    >
                      <span class="glyph" aria-hidden="true">📋</span>
                    </button>
                    <button
                      type="button"
                      class="btn-icon"
                      aria-label={t("common.edit")}
                      title={t("common.edit")}
                      onclick={() => openEdit(card)}
                    >
                      <span class="glyph" aria-hidden="true">✏️</span>
                    </button>
                  </div>
                </td>
              </tr>
            {:else}
              <tr>
                <td colspan="9" class="empty-note">
                  {listLoading ? t("common.loading") : t("card.emptyList")}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </div>
  </section>
</div>

{#if formMode}
  <div class="overlay" role="presentation">
    <div
      class="modal card card-form-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="card-form-title"
    >
      <StudentCardForm
        mode={formMode}
        card={formMode === "edit" ? editingCard ?? undefined : undefined}
        onSaved={handleSaved}
        onCancel={closeForm}
        {onToast}
      />
    </div>
  </div>
{/if}

{#if visitsCard}
  <StudentVisitHistoryModal
    studentId={visitsCard.student_id}
    studentName={visitsCard.full_name}
    onClose={() => (visitsCard = null)}
    {onToast}
  />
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

  .search-field .input::-webkit-search-decoration {
    -webkit-appearance: none;
    appearance: none;
  }

  .table-scroll {
    overflow: clip;
  }

  @media (max-width: 1150px) {
    .table-scroll {
      overflow-x: auto;
    }
  }

  .cards-table {
    table-layout: fixed;
    min-width: 1080px;
  }

  .cards-table th {
    position: sticky;
    top: 44px;
    z-index: 1;
    padding: 12px 16px;
    background: var(--surface-muted);
    border-bottom: 0;
    box-shadow: inset 0 -1px 0 var(--border);
  }

  .cards-table thead th:first-child {
    border-top-left-radius: calc(var(--radius-card) - 1px);
  }

  .cards-table thead th:last-child {
    border-top-right-radius: calc(var(--radius-card) - 1px);
  }

  .cards-table tbody tr:last-child td:first-child {
    border-bottom-left-radius: calc(var(--radius-card) - 1px);
  }

  .cards-table tbody tr:last-child td:last-child {
    border-bottom-right-radius: calc(var(--radius-card) - 1px);
  }

  .cards-table td {
    padding: 12px 16px;
    vertical-align: top;
  }

  .clamp {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .comment-clamp {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }

  .nowrap {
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
    white-space: nowrap;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .empty-cell {
    color: var(--ink-secondary);
  }

  .row-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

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

  .card-form-modal {
    width: min(720px, 100%);
    max-height: min(88vh, 900px);
    overflow-y: auto;
  }
</style>
