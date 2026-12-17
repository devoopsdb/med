<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import StudentCardForm from "../components/StudentCardForm.svelte";
  import StudentVisitHistoryModal from "../components/StudentVisitHistoryModal.svelte";
  import {
    getStudentCard,
    listDispensings,
    listStudents,
    type DispensingRecord,
    type StudentCard,
    type StudentSummary,
  } from "../api";
  import { formatDisplayDate, formatIssuedDisplay } from "../dates";
  import { formatAge, t } from "../i18n/index.svelte";

  interface Props {
    visible: boolean;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { visible, onToast }: Props = $props();

  let students = $state<StudentSummary[]>([]);
  let search = $state("");
  let listLoading = $state(false);
  let selectedId = $state<number | null>(null);
  let card = $state<StudentCard | null>(null);
  let cardLoading = $state(false);
  let recentVisits = $state<DispensingRecord[]>([]);
  let visitTotal = $state(0);
  let historyOpen = $state(false);
  let mode = $state<"view" | "edit" | "create">("view");
  let searchTimer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!visible) return;
    untrack(() => {
      void reloadStudents();
      if (selectedId !== null) void loadStudent(selectedId);
    });
  });

  async function reloadStudents() {
    listLoading = true;
    try {
      const list = await listStudents(search.trim() || undefined);
      students = list;
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      listLoading = false;
    }
  }

  async function loadVisits(studentId: number) {
    try {
      const visits = await listDispensings({ student_id: studentId, limit: 3, offset: 0 });
      if (selectedId !== studentId) return;
      recentVisits = visits.items;
      visitTotal = visits.total;
    } catch (error) {
      onToast(String(error), "error");
      if (selectedId === studentId) {
        recentVisits = [];
        visitTotal = 0;
      }
    }
  }

  async function loadStudent(studentId: number) {
    cardLoading = true;
    try {
      const [cardData, visits] = await Promise.all([
        getStudentCard(studentId),
        listDispensings({ student_id: studentId, limit: 3, offset: 0 }),
      ]);
      if (selectedId !== studentId) return;
      card = cardData;
      recentVisits = visits.items;
      visitTotal = visits.total;
    } catch (error) {
      onToast(String(error), "error");
      if (selectedId === studentId) {
        card = null;
        recentVisits = [];
        visitTotal = 0;
      }
    } finally {
      cardLoading = false;
    }
  }

  function selectStudent(studentId: number) {
    selectedId = studentId;
    mode = "view";
    historyOpen = false;
    void loadStudent(studentId);
  }

  function handleSearch(event: Event) {
    search = (event.currentTarget as HTMLInputElement).value;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => void reloadStudents(), 250);
  }

  function openCreate() {
    mode = "create";
  }

  function openEdit() {
    if (card) mode = "edit";
  }

  function closeForm() {
    mode = "view";
  }

  async function handleSaved(saved: StudentCard) {
    mode = "view";
    selectedId = saved.student_id;
    card = saved;
    recentVisits = [];
    visitTotal = 0;
    await reloadStudents();
    await loadVisits(saved.student_id);
  }

  const birthDateLabel = $derived(
    card?.birth_date ? formatDisplayDate(card.birth_date) : t("card.emptyValue"),
  );
  const ageLabel = $derived(formatAge(card?.birth_date) || t("card.emptyValue"));
  const gradeLabel = $derived(card?.grade_name ?? t("card.emptyValue"));
</script>

<div class="page">
  <aside class="card list-panel" aria-label={t("card.listAria")}>
    <div class="list-search">
      <label class="visually-hidden" for="student-search">{t("card.searchAria")}</label>
      <input
        id="student-search"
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
    <ul class="student-list">
      {#each students as student (student.id)}
        <li>
          <button
            type="button"
            class="student-item"
            class:active={student.id === selectedId}
            onclick={() => selectStudent(student.id)}
          >
            {student.full_name}
          </button>
        </li>
      {:else}
        <li class="empty-note">
          {listLoading ? t("common.loading") : t("card.emptyList")}
        </li>
      {/each}
    </ul>
  </aside>

  <section class="card card-panel" aria-live="polite">
    {#if mode === "create"}
      <StudentCardForm
        mode="create"
        onSaved={handleSaved}
        onCancel={closeForm}
        {onToast}
      />
    {:else if mode === "edit" && card}
      <StudentCardForm
        mode="edit"
        {card}
        onSaved={handleSaved}
        onCancel={closeForm}
        {onToast}
      />
    {:else if card}
      <article class="card-view" aria-labelledby="card-title">
        <header class="card-head">
          <h2 id="card-title">{card.full_name}</h2>
          <button type="button" class="btn btn-secondary" onclick={openEdit}>
            {t("common.edit")}
          </button>
        </header>

        <div class="card-meta">
          <span class="meta-item">
            {t("field.birthDate")}: <span>{birthDateLabel}</span>
          </span>
          <span class="meta-item">{t("card.age")}: {ageLabel}</span>
          <span class="meta-item">{t("field.grade")}: {gradeLabel}</span>
        </div>

        <section class="card-section" aria-labelledby="card-illnesses-title">
          <h3 id="card-illnesses-title">{t("card.illnesses")}</h3>
          {#if card.illnesses.length > 0}
            <ul class="chips">
              {#each card.illnesses as value (value)}
                <li class="chip">{value}</li>
              {/each}
            </ul>
          {:else}
            <p class="empty-note">{t("card.emptyValue")}</p>
          {/if}
        </section>

        <section class="card-section" aria-labelledby="card-allergies-title">
          <h3 id="card-allergies-title">{t("card.allergies")}</h3>
          {#if card.allergies.length > 0}
            <ul class="chips">
              {#each card.allergies as value (value)}
                <li class="chip">{value}</li>
              {/each}
            </ul>
          {:else}
            <p class="empty-note">{t("card.emptyValue")}</p>
          {/if}
        </section>

        <section class="card-section" aria-labelledby="card-comment-title">
          <h3 id="card-comment-title">{t("field.comment")}</h3>
          {#if card.comment}
            <p class="comment-text">{card.comment}</p>
          {:else}
            <p class="empty-note">{t("card.emptyValue")}</p>
          {/if}
        </section>

        <section class="card-section visits-section" aria-labelledby="card-visits-title">
          <div class="visits-head">
            <h3 id="card-visits-title">{t("card.visits")}</h3>
            {#if visitTotal > 0}
              <button
                type="button"
                class="btn btn-secondary"
                onclick={() => (historyOpen = true)}
              >
                {t("card.fullHistory")}
              </button>
            {/if}
          </div>
          {#if recentVisits.length === 0}
            <p class="empty-note">{t("card.noVisits")}</p>
          {:else}
            <ul class="visit-list">
              {#each recentVisits as visit (visit.id)}
                <li class="visit-item">
                  <div class="visit-head">
                    <span class="visit-time">{formatIssuedDisplay(visit.issued_at)}</span>
                    {#if visit.sent_home}
                      <span
                        class="glyph-mark"
                        role="img"
                        aria-label={t("journal.colHome")}
                        title={t("journal.colHome")}
                      >
                        <span class="glyph" aria-hidden="true">🏠</span>
                      </span>
                    {/if}
                  </div>
                  <dl class="visit-grid">
                    <div>
                      <dt>{t("journal.colMedications")}</dt>
                      <dd>
                        <div class="chips">
                          {#each visit.medications as line (line.medication_id)}
                            <span class="chip">{line.name} × {line.quantity}</span>
                          {:else}
                            <span class="empty-note">{t("card.emptyValue")}</span>
                          {/each}
                        </div>
                      </dd>
                    </div>
                    <div>
                      <dt>{t("journal.colFirstAid")}</dt>
                      <dd>
                        <div class="chips">
                          {#each visit.first_aid as value (value)}
                            <span class="chip">{value}</span>
                          {:else}
                            <span class="empty-note">{t("card.emptyValue")}</span>
                          {/each}
                        </div>
                      </dd>
                    </div>
                    <div>
                      <dt>{t("journal.colDiagnosis")}</dt>
                      <dd>{visit.diagnosis_name ?? t("card.emptyValue")}</dd>
                    </div>
                    <div>
                      <dt>{t("journal.colNote")}</dt>
                      <dd>{visit.note_name ?? t("card.emptyValue")}</dd>
                    </div>
                  </dl>
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      </article>
    {:else}
      <p class="empty-note">{cardLoading ? t("common.loading") : t("card.emptySelection")}</p>
    {/if}
  </section>
</div>

{#if historyOpen && selectedId !== null && card}
  <StudentVisitHistoryModal
    studentId={selectedId}
    studentName={card.full_name}
    onClose={() => (historyOpen = false)}
    {onToast}
  />
{/if}

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(220px, 280px) minmax(0, 1fr);
    gap: 20px;
    align-items: start;
  }

  .list-panel {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    min-width: 0;
  }

  .student-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: calc(100vh - 220px);
    overflow-y: auto;
  }

  .student-item {
    width: 100%;
    padding: 8px 10px;
    border: 1px solid transparent;
    border-radius: var(--radius-input);
    background: transparent;
    color: var(--ink);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .student-item:hover {
    background: var(--surface-muted);
  }

  .student-item.active {
    border-color: var(--focus-blue);
    background: var(--surface-muted);
  }

  .card-panel {
    padding: 20px;
    min-width: 0;
  }

  .card-view {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
  }

  .card-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .card-head h2 {
    margin: 0;
  }

  .card-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 18px;
    color: var(--ink-secondary);
    font-size: 14px;
  }

  .card-section h3 {
    margin: 0 0 8px;
    font-size: 14px;
  }

  .visits-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 8px;
  }

  .visits-head h3 {
    margin: 0;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    padding: 3px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    font-size: 14px;
  }

  .comment-text {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .empty-note {
    margin: 0;
    color: var(--ink-secondary);
    font-size: 14px;
  }

  .visit-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .visit-item {
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-input);
    min-width: 0;
  }

  .visit-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 8px;
  }

  .visit-time {
    font-size: 14px;
    color: var(--ink-secondary);
  }

  .visit-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px 16px;
    margin: 0;
  }

  .visit-grid dt {
    margin-bottom: 2px;
    color: var(--ink-secondary);
    font-size: 12px;
  }

  .visit-grid dd {
    margin: 0;
    font-size: 14px;
    overflow-wrap: anywhere;
  }

  .glyph-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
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

  @media (max-width: 700px) {
    .visit-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
