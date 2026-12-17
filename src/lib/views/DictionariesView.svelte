<script lang="ts">
  import { t } from "../i18n/index.svelte";
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import DictionaryCard from "../components/DictionaryCard.svelte";
  import DictionaryListModal from "../components/DictionaryListModal.svelte";
  import DictionaryRows from "../components/DictionaryRows.svelte";
  import type { DictionaryRowView } from "../dictionaryRow";
  import {
    deleteMedication,
    deleteStudent,
    listMedications,
    listStudents,
    updateMedication,
    updateStudent,
    type MedicationSummary,
    type StudentSummary,
  } from "../api";

  interface Props {
    visible: boolean;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { visible, onToast }: Props = $props();

  /** Сколько строк карточка показывает до кнопки «Показать все». */
  const PREVIEW_LIMIT = 5;

  let students = $state<StudentSummary[]>([]);
  let medications = $state<MedicationSummary[]>([]);
  let loading = $state(false);
  let busy = $state(false);

  let studentsOpen = $state(false);
  let medicationsOpen = $state(false);
  let deletingStudent = $state<DictionaryRowView | null>(null);
  let deletingMedication = $state<DictionaryRowView | null>(null);

  // Превью и окно работают с общей формой строки, поэтому видят один и тот же
  // порядок: бэкенд уже отсортировал его по нормализованному имени.
  const studentRows = $derived<DictionaryRowView[]>(
    students.map((student) => ({ id: student.id, name: student.full_name })),
  );
  const medicationRows = $derived<DictionaryRowView[]>(
    medications.map((medication) => ({ id: medication.id, name: medication.name })),
  );

  const studentPreview = $derived(studentRows.slice(0, PREVIEW_LIMIT));
  const medicationPreview = $derived(medicationRows.slice(0, PREVIEW_LIMIT));
  const studentsHasMore = $derived(studentRows.length > PREVIEW_LIMIT);
  const medicationsHasMore = $derived(medicationRows.length > PREVIEW_LIMIT);

  $effect(() => {
    if (!visible) return;
    untrack(() => void reload());
  });

  async function reload() {
    loading = true;
    try {
      const [studentList, medicationList] = await Promise.all([
        listStudents(),
        listMedications(),
      ]);
      students = studentList;
      medications = medicationList;
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  /** Отказ бэкенда пробрасывается в таблицу: она показывает его в строке правки. */
  async function saveStudent(id: number, name: string) {
    await updateStudent(id, name);
    onToast(t("dict.updated"), "success");
    await reload();
  }

  async function saveMedication(id: number, name: string) {
    await updateMedication(id, name);
    onToast(t("dict.updated"), "success");
    await reload();
  }

  function startDeleteStudent(row: DictionaryRowView) {
    deletingStudent = row;
  }

  function startDeleteMedication(row: DictionaryRowView) {
    deletingMedication = row;
  }

  async function confirmDeleteStudent() {
    if (!deletingStudent || busy) return;
    busy = true;
    try {
      await deleteStudent(deletingStudent.id);
      deletingStudent = null;
      onToast(t("dict.deleted"), "success");
      await reload();
    } catch (error) {
      deletingStudent = null;
      onToast(String(error), "error");
    } finally {
      busy = false;
    }
  }

  async function confirmDeleteMedication() {
    if (!deletingMedication || busy) return;
    busy = true;
    try {
      await deleteMedication(deletingMedication.id);
      deletingMedication = null;
      onToast(t("dict.deleted"), "success");
      await reload();
    } catch (error) {
      deletingMedication = null;
      onToast(String(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

<div class="page">
  <section class="card section-card" aria-labelledby="students-title">
    <header class="section-head">
      <div class="section-title">
        <h2 id="students-title">{t("dict.students")}</h2>
        <span class="muted">{t("dict.total", { count: students.length })}</span>
      </div>
      <p class="muted section-hint">{t("dict.studentsHint")}</p>
    </header>

    <DictionaryRows
      rows={studentPreview}
      nameLabel={t("journal.colFullName")}
      {loading}
      emptyText={t("dict.studentsEmpty")}
      emptyError={t("dict.errStudentName")}
      onSave={saveStudent}
      onDelete={startDeleteStudent}
    />

    {#if studentsHasMore}
      <div class="card-foot">
        <button type="button" class="btn btn-secondary" onclick={() => (studentsOpen = true)}>
          {t("dict.showAll")}
        </button>
      </div>
    {/if}
  </section>

  <section class="card section-card" aria-labelledby="medications-title">
    <header class="section-head">
      <div class="section-title">
        <h2 id="medications-title">{t("dict.medications")}</h2>
        <span class="muted">{t("dict.total", { count: medications.length })}</span>
      </div>
      <p class="muted section-hint">{t("dict.medicationsHint")}</p>
    </header>

    <DictionaryRows
      rows={medicationPreview}
      nameLabel={t("reports.colName")}
      {loading}
      emptyText={t("dict.medicationsEmpty")}
      emptyError={t("dict.errMedicationName")}
      onSave={saveMedication}
      onDelete={startDeleteMedication}
    />

    {#if medicationsHasMore}
      <div class="card-foot">
        <button type="button" class="btn btn-secondary" onclick={() => (medicationsOpen = true)}>
          {t("dict.showAll")}
        </button>
      </div>
    {/if}
  </section>

  <DictionaryCard
    kind="diagnosis"
    title={t("dict.diagnoses")}
    hint={t("dict.diagnosesHint")}
    emptyText={t("dict.diagnosesEmpty")}
    {visible}
    {onToast}
  />

  <DictionaryCard
    kind="note"
    title={t("dict.notes")}
    hint={t("dict.notesHint")}
    emptyText={t("dict.notesEmpty")}
    {visible}
    {onToast}
  />

  <DictionaryCard
    kind="grade"
    title={t("dict.grades")}
    hint={t("dict.gradesHint")}
    emptyText={t("dict.gradesEmpty")}
    {visible}
    {onToast}
  />

  <DictionaryCard
    kind="first_aid"
    title={t("dict.firstAid")}
    hint={t("dict.firstAidHint")}
    emptyText={t("dict.firstAidEmpty")}
    {visible}
    {onToast}
  />

  <DictionaryCard
    kind="illness"
    title={t("dict.illnesses")}
    hint={t("dict.illnessesHint")}
    emptyText={t("dict.illnessesEmpty")}
    {visible}
    {onToast}
  />

  <DictionaryCard
    kind="allergy"
    title={t("dict.allergies")}
    hint={t("dict.allergiesHint")}
    emptyText={t("dict.allergiesEmpty")}
    {visible}
    {onToast}
  />

  <DictionaryCard
    kind="vaccination"
    title={t("dict.vaccinations")}
    hint={t("dict.vaccinationsHint")}
    emptyText={t("dict.vaccinationsEmpty")}
    {visible}
    {onToast}
  />
</div>

{#if studentsOpen}
  <DictionaryListModal
    kind="student"
    title={t("dict.students")}
    rows={studentRows}
    nameLabel={t("journal.colFullName")}
    {loading}
    emptyText={t("dict.studentsEmpty")}
    emptyError={t("dict.errStudentName")}
    closeOnEscape={deletingStudent === null}
    onSave={saveStudent}
    onDelete={startDeleteStudent}
    onClose={() => (studentsOpen = false)}
  />
{/if}

{#if deletingStudent}
  <div class="overlay" role="presentation">
    <div class="modal card" role="dialog" aria-modal="true" aria-labelledby="delete-student-title">
      <h2 id="delete-student-title">{t("dict.deleteStudentTitle")}</h2>
      <p class="muted">
        {t("dict.deleteStudentBody", { name: deletingStudent.name })}
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (deletingStudent = null)}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          disabled={busy}
          onclick={() => void confirmDeleteStudent()}
        >
          {busy ? t("common.deleting") : t("common.delete")}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if medicationsOpen}
  <DictionaryListModal
    kind="medication"
    title={t("dict.medications")}
    rows={medicationRows}
    nameLabel={t("reports.colName")}
    {loading}
    emptyText={t("dict.medicationsEmpty")}
    emptyError={t("dict.errMedicationName")}
    closeOnEscape={deletingMedication === null}
    onSave={saveMedication}
    onDelete={startDeleteMedication}
    onClose={() => (medicationsOpen = false)}
  />
{/if}

{#if deletingMedication}
  <div class="overlay" role="presentation">
    <div
      class="modal card"
      role="dialog"
      aria-modal="true"
      aria-labelledby="delete-medication-title"
    >
      <h2 id="delete-medication-title">{t("dict.deleteMedicationTitle")}</h2>
      <p class="muted">
        {t("dict.deleteMedicationBody", { name: deletingMedication.name })}
      </p>
      <div class="modal-actions">
        <button
          type="button"
          class="btn btn-secondary"
          onclick={() => (deletingMedication = null)}
        >
          {t("common.cancel")}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          disabled={busy}
          onclick={() => void confirmDeleteMedication()}
        >
          {busy ? t("common.deleting") : t("common.delete")}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .page {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 24px;
  }

  @media (min-width: 1400px) {
    .page {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
