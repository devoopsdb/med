<script lang="ts">
  import { t } from "../i18n/index.svelte";
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import DictionaryCard from "../components/DictionaryCard.svelte";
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

  let students = $state<StudentSummary[]>([]);
  let medications = $state<MedicationSummary[]>([]);
  let loading = $state(false);

  let editingStudentId = $state<number | null>(null);
  let studentName = $state("");
  let studentError = $state("");

  let editingMedicationId = $state<number | null>(null);
  let medicationName = $state("");
  let medicationError = $state("");

  let deletingStudent = $state<StudentSummary | null>(null);
  let deletingMedication = $state<MedicationSummary | null>(null);
  let busy = $state(false);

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

  function startEditStudent(student: StudentSummary) {
    editingStudentId = student.id;
    studentName = student.full_name;
    studentError = "";
  }

  async function saveStudent(id: number) {
    if (busy) return;
    studentError = "";
    if (!studentName.trim()) {
      studentError = t("dict.errStudentName");
      return;
    }
    busy = true;
    try {
      await updateStudent(id, studentName.trim());
      editingStudentId = null;
      onToast(t("dict.updated"), "success");
      await reload();
    } catch (error) {
      studentError = String(error);
    } finally {
      busy = false;
    }
  }

  function startEditMedication(medication: MedicationSummary) {
    editingMedicationId = medication.id;
    medicationName = medication.name;
    medicationError = "";
  }

  async function saveMedication(id: number) {
    if (busy) return;
    medicationError = "";
    if (!medicationName.trim()) {
      medicationError = t("dict.errMedicationName");
      return;
    }
    busy = true;
    try {
      await updateMedication(id, medicationName.trim());
      editingMedicationId = null;
      onToast(t("dict.updated"), "success");
      await reload();
    } catch (error) {
      medicationError = String(error);
    } finally {
      busy = false;
    }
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

    <table class="table">
      <thead>
        <tr>
          <th>{t("journal.colFullName")}</th>
          <th class="numeric">{t("dict.colDispensing")}</th>
          <th class="numeric">{t("dict.colTotalPcs", { unit: t("common.pcs") })}</th>
          <th><span class="visually-hidden">{t("common.actions")}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each students as student (student.id)}
          {#if editingStudentId === student.id}
            <tr class="editing-row">
              <td colspan="4">
                <div class="inline-form">
                  <input class="input" aria-label={t("field.fullName")} bind:value={studentName} />
                  <button
                    type="button"
                    class="btn btn-sm btn-primary"
                    disabled={busy}
                    onclick={() => void saveStudent(student.id)}
                  >
                    {t("common.save")}
                  </button>
                  <button
                    type="button"
                    class="btn btn-sm btn-secondary"
                    onclick={() => (editingStudentId = null)}
                  >
                    {t("common.cancel")}
                  </button>
                </div>
                {#if studentError}<span class="field-error">{studentError}</span>{/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td>{student.full_name}</td>
              <td class="numeric">{student.dispensing_count}</td>
              <td class="numeric">{student.total_quantity}</td>
              <td class="actions">
                <button
                  type="button"
                  class="btn btn-sm btn-secondary"
                  onclick={() => startEditStudent(student)}
                >
                  {t("common.rename")}
                </button>
                <button
                  type="button"
                  class="btn btn-sm btn-link-danger"
                  onclick={() => (deletingStudent = student)}
                >
                  {t("common.delete")}
                </button>
              </td>
            </tr>
          {/if}
        {:else}
          <tr>
            <td colspan="4" class="empty-note">
              {loading ? t("common.loading") : t("dict.studentsEmpty")}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <section class="card section-card" aria-labelledby="medications-title">
    <header class="section-head">
      <div class="section-title">
        <h2 id="medications-title">{t("dict.medications")}</h2>
        <span class="muted">{t("dict.total", { count: medications.length })}</span>
      </div>
      <p class="muted section-hint">{t("dict.medicationsHint")}</p>
    </header>

    <table class="table">
      <thead>
        <tr>
          <th>{t("reports.colName")}</th>
          <th class="numeric">{t("dict.colDispensing")}</th>
          <th class="numeric">{t("dict.colTotalPcs", { unit: t("common.pcs") })}</th>
          <th><span class="visually-hidden">{t("common.actions")}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each medications as medication (medication.id)}
          {#if editingMedicationId === medication.id}
            <tr class="editing-row">
              <td colspan="4">
                <div class="inline-form">
                  <input class="input" aria-label={t("field.medication")} bind:value={medicationName} />
                  <button
                    type="button"
                    class="btn btn-sm btn-primary"
                    disabled={busy}
                    onclick={() => void saveMedication(medication.id)}
                  >
                    {t("common.save")}
                  </button>
                  <button
                    type="button"
                    class="btn btn-sm btn-secondary"
                    onclick={() => (editingMedicationId = null)}
                  >
                    {t("common.cancel")}
                  </button>
                </div>
                {#if medicationError}<span class="field-error">{medicationError}</span>{/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td>{medication.name}</td>
              <td class="numeric">{medication.dispensing_count}</td>
              <td class="numeric">{medication.total_quantity}</td>
              <td class="actions">
                <button
                  type="button"
                  class="btn btn-sm btn-secondary"
                  onclick={() => startEditMedication(medication)}
                >
                  {t("common.rename")}
                </button>
                <button
                  type="button"
                  class="btn btn-sm btn-link-danger"
                  onclick={() => (deletingMedication = medication)}
                >
                  {t("common.delete")}
                </button>
              </td>
            </tr>
          {/if}
        {:else}
          <tr>
            <td colspan="4" class="empty-note">
              {loading ? t("common.loading") : t("dict.medicationsEmpty")}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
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
</div>

{#if deletingStudent}
  <div class="overlay" role="presentation">
    <div class="modal card" role="dialog" aria-modal="true" aria-labelledby="delete-student-title">
      <h2 id="delete-student-title">{t("dict.deleteStudentTitle")}</h2>
      <p class="muted">
        {t("dict.deleteStudentBody", { name: deletingStudent.full_name })}
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (deletingStudent = null)}>
          {t("common.cancel")}
        </button>
        <button type="button" class="btn btn-danger" disabled={busy} onclick={() => void confirmDeleteStudent()}>
          {busy ? t("common.deleting") : t("common.delete")}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if deletingMedication}
  <div class="overlay" role="presentation">
    <div class="modal card" role="dialog" aria-modal="true" aria-labelledby="delete-medication-title">
      <h2 id="delete-medication-title">{t("dict.deleteMedicationTitle")}</h2>
      <p class="muted">
        {t("dict.deleteMedicationBody", { name: deletingMedication.name })}
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (deletingMedication = null)}>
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

  .editing-row td {
    background: var(--white);
  }

</style>
