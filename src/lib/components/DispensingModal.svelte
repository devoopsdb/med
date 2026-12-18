<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import ChipListInput from "./ChipListInput.svelte";
  import DateTimeField from "./DateTimeField.svelte";
  import DictionaryField from "./DictionaryField.svelte";
  import MedicationListInput from "./MedicationListInput.svelte";
  import StudentCardForm from "./StudentCardForm.svelte";
  import {
    createDispensing,
    findStudentCard,
    searchDictionary,
    searchMedications,
    searchStudents,
    updateDispensing,
    type CreateDispensingInput,
    type CreateMedicationLine,
    type DispensingRecord,
    type StudentCard,
  } from "../api";
  import { combineDateTime, nowTimeHm, splitIssued, todayIso } from "../dates";
  import { formatTemperature, t } from "../i18n/index.svelte";

  interface Props {
    mode: "create" | "edit";
    record?: DispensingRecord;
    onClose: () => void;
    onSaved: (mode: "create" | "edit") => void;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { mode, record, onClose, onSaved, onToast }: Props = $props();

  const TEMPERATURE_MIN = 30;
  const TEMPERATURE_MAX = 45;

  interface FieldErrors {
    full?: string;
    grade?: string;
    medications?: string;
    issued?: string;
    temperature?: string;
  }

  // Модалка монтируется на каждое открытие (`{{#if}}` в родителе), поэтому
  // значения пропсов ниже читаются один раз — это осознанный снимок.
  const initial = untrack(() => {
    const moment = record
      ? splitIssued(record.issued_at)
      : { date: todayIso(), time: nowTimeHm() };
    return {
      fullName: record?.full_name ?? "",
      grade: record?.grade_name ?? "",
      medications: (record
        ? record.medications.map((line) => ({
            medication_name: line.name,
            quantity: line.quantity,
          }))
        : []) as CreateMedicationLine[],
      date: moment.date,
      time: moment.time,
      diagnosis: record?.diagnosis_name ?? "",
      note: record?.note_name ?? "",
      temperature:
        record && record.temperature !== null
          ? formatTemperature(record.temperature)
          : "",
      sentHome: record?.sent_home ?? false,
      firstAid: record ? [...record.first_aid] : [],
    };
  });

  let fullName = $state(initial.fullName);
  let grade = $state(initial.grade);
  let medications = $state<CreateMedicationLine[]>(initial.medications);
  let draftName = $state("");
  let draftQuantity = $state("1");
  let date = $state(initial.date);
  let time = $state(initial.time);
  let diagnosis = $state(initial.diagnosis);
  let note = $state(initial.note);
  let temperature = $state(initial.temperature);
  let sentHome = $state(initial.sentHome);
  let firstAid = $state<string[]>(initial.firstAid);
  let firstAidDraft = $state("");
  let errors = $state<FieldErrors>({});
  let saving = $state(false);
  let lookupTimer: ReturnType<typeof setTimeout> | undefined;
  let lookupSeq = 0;
  let cardModalMode = $state<"create" | "edit" | null>(null);
  let cardModalCard = $state<StudentCard | undefined>(undefined);
  let cardLookupBusy = $state(false);

  onDestroy(() => {
    if (lookupTimer) clearTimeout(lookupTimer);
  });

  async function lookupStudentCard(name: string) {
    const query = name.trim();
    if (!query) return;
    const seq = ++lookupSeq;
    try {
      const found = await findStudentCard(query);
      if (seq !== lookupSeq || !found) return;
      if (found.grade_name) grade = found.grade_name;
    } catch {
      // Подсказка класса не должна мешать заполнению формы.
    }
  }

  function handleNameInput(value: string) {
    fullName = value;
    if (lookupTimer) clearTimeout(lookupTimer);
    lookupTimer = setTimeout(() => void lookupStudentCard(value), 250);
  }

  function handleNameSelect(value: string) {
    fullName = value;
    if (lookupTimer) clearTimeout(lookupTimer);
    void lookupStudentCard(value);
  }

  async function openStudentCard() {
    if (cardLookupBusy) return;
    const query = fullName.trim().replace(/\s+/g, " ");
    if (!query) {
      errors = { ...errors, full: t("form.errName") };
      document.getElementById("modal-full-name")?.focus();
      return;
    }
    cardLookupBusy = true;
    try {
      const existing = await findStudentCard(query);
      const draftGrade = grade.trim();
      if (existing) {
        cardModalCard = {
          ...existing,
          grade_name: existing.grade_name ?? (draftGrade || null),
        };
        cardModalMode = "edit";
      } else {
        cardModalCard = {
          student_id: 0,
          full_name: query,
          birth_date: null,
          grade_name: draftGrade || null,
          comment: null,
          illnesses: [],
          allergies: [],
          vaccinations: [],
        };
        cardModalMode = "create";
      }
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      cardLookupBusy = false;
    }
  }

  function closeCardModal() {
    cardModalMode = null;
    cardModalCard = undefined;
  }

  function handleCardSaved(saved: StudentCard) {
    if (lookupTimer) clearTimeout(lookupTimer);
    fullName = saved.full_name;
    grade = saved.grade_name ?? "";
    errors = {};
    closeCardModal();
  }

  const normalize = (value: string) =>
    value.trim().replace(/\s+/g, " ").toLowerCase();

  function addMedication(line: CreateMedicationLine) {
    medications = [...medications, line];
  }

  function changeMedicationQuantity(index: number, quantity: number) {
    medications = medications.map((line, position) =>
      position === index ? { ...line, quantity } : line,
    );
  }

  function removeMedication(index: number) {
    medications = medications.filter((_, position) => position !== index);
  }

  /** Текст, оставшийся в строке ввода, добавляется к набору при сохранении. */
  function medicationsForSave(): CreateMedicationLine[] {
    const display = draftName.trim().replace(/\s+/g, " ");
    if (!display) return medications;
    const text = draftQuantity.trim();
    if (!/^\d+$/.test(text)) return medications;
    const quantity = Number(text);
    if (quantity < 1) return medications;
    if (medications.some((line) => normalize(line.medication_name) === normalize(display))) {
      return medications;
    }
    return [...medications, { medication_name: display, quantity }];
  }

  function parseTemperature(raw: string): { value: number | null; error?: string } {
    const text = raw.trim().replace(",", ".");
    if (!text) return { value: null };
    if (!/^\d+(\.\d+)?$/.test(text)) {
      return { value: null, error: t("form.errTemperatureNumber") };
    }
    const value = Number(text);
    if (!Number.isFinite(value)) {
      return { value: null, error: t("form.errTemperatureNumber") };
    }
    if (value < TEMPERATURE_MIN || value > TEMPERATURE_MAX) {
      return {
        value: null,
        error: t("form.errTemperatureRange", {
        min: formatTemperature(TEMPERATURE_MIN),
        max: formatTemperature(TEMPERATURE_MAX),
      }),
      };
    }
    return { value: Math.round(value * 10) / 10 };
  }

  function addFirstAid(value: string) {
    const display = value.trim().replace(/\s+/g, " ");
    if (!display) return;
    if (firstAid.some((item) => normalize(item) === normalize(display))) return;
    firstAid = [...firstAid, display];
  }

  function removeFirstAid(value: string) {
    firstAid = firstAid.filter((item) => item !== value);
  }

  function firstAidForSave(): string[] {
    const display = firstAidDraft.trim().replace(/\s+/g, " ");
    if (!display) return firstAid;
    if (firstAid.some((item) => normalize(item) === normalize(display))) return firstAid;
    return [...firstAid, display];
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;

    const next: FieldErrors = {};
    if (!fullName.trim()) next.full = t("form.errName");
    if (!grade.trim()) next.grade = t("form.errGrade");

    // Визит без лекарств допустим: помощь оказана, препарат не понадобился.
    // Проверка ниже ловит другой случай — набранное, но не разобранное название
    // (например, стёртое количество): иначе строка потерялась бы молча.
    const lines = medicationsForSave();
    const draftDisplay = draftName.trim().replace(/\s+/g, " ");
    if (
      draftDisplay &&
      !lines.some((line) => normalize(line.medication_name) === normalize(draftDisplay))
    ) {
      next.medications = t("form.errMedications");
    }

    const parsed = combineDateTime(date, time);
    if (parsed.error) next.issued = parsed.error;

    const parsedTemperature = parseTemperature(temperature);
    if (parsedTemperature.error) next.temperature = parsedTemperature.error;

    errors = next;
    if (Object.keys(next).length > 0 || !parsed.iso) return;

    const input: CreateDispensingInput = {
      full_name: fullName.trim(),
      issued_at: parsed.iso,
      medications: lines,
      grade: grade.trim(),
      diagnosis: diagnosis.trim() || null,
      note: note.trim() || null,
      temperature: parsedTemperature.value,
      sent_home: sentHome,
      first_aid: firstAidForSave(),
    };

    saving = true;
    try {
      if (mode === "edit" && record) {
        await updateDispensing(record.id, input);
      } else {
        await createDispensing(input);
      }
      onSaved(mode);
      onToast(mode === "edit" ? t("form.updated") : t("form.saved"), "success");
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      saving = false;
    }
  }
</script>

<div class="overlay" role="presentation">
  <div class="modal card" role="dialog" aria-modal="true" aria-labelledby="dispensing-modal-title">
    <div class="modal-head">
      <h2 id="dispensing-modal-title">
        {mode === "edit" ? t("form.titleEdit") : t("form.titleNew")}
      </h2>
      <button
        type="button"
        class="btn btn-secondary btn-sm open-card"
        disabled={cardLookupBusy}
        onclick={() => void openStudentCard()}
      >
        <span class="glyph" aria-hidden="true">🩺</span>
        {t("form.openMedicalCard")}
      </button>
    </div>

    <form onsubmit={submit} novalidate>
      <div class="grid">
        <div class="field">
          <label class="field-label" for="modal-full-name">{t("field.fullName")} <span class="required">*</span></label>
          <AutocompleteInput
            inputId="modal-full-name"
            value={fullName}
            placeholder={t("field.fullNamePlaceholder")}
            ariaLabel={t("field.fullName")}
            invalid={Boolean(errors.full)}
            fetchSuggestions={(query) => searchStudents(query)}
            onInput={handleNameInput}
            onSelect={handleNameSelect}
          />
          {#if errors.full}<span class="field-error">{errors.full}</span>{/if}
        </div>

        <DictionaryField
          kind="grade"
          label={t("field.grade")}
          inputId="modal-grade"
          value={grade}
          placeholder={t("field.gradePlaceholder")}
          required
          invalid={Boolean(errors.grade)}
          onInput={(value) => (grade = value)}
        />
        {#if errors.grade}<span class="field-error">{errors.grade}</span>{/if}
      </div>

      <div class="field medications-field">
        <span class="field-label">{t("journal.colMedications")} <span class="required">*</span></span>
        <MedicationListInput
          lines={medications}
          bind:draftName
          bind:draftQuantity
          invalid={Boolean(errors.medications)}
          fetchSuggestions={(query) => searchMedications(query)}
          onAdd={addMedication}
          onChangeQuantity={changeMedicationQuantity}
          onRemove={removeMedication}
        />
        {#if errors.medications}<span class="field-error">{errors.medications}</span>{/if}
      </div>
      <div class="field field-issued">
        <label class="field-label" for="modal-date">{t("journal.colDateTime")} <span class="required">*</span></label>
        <DateTimeField
          dateInputId="modal-date"
          timeInputId="modal-time"
          {date}
          {time}
          invalid={Boolean(errors.issued)}
          onDate={(value) => (date = value)}
          onTime={(value) => (time = value)}
        />
        {#if errors.issued}<span class="field-error">{errors.issued}</span>{/if}
      </div>
      <div class="grid">
        <div class="field field-narrow">
          <label class="field-label" for="modal-temperature">{t("field.temperature")}</label>
          <input
            id="modal-temperature"
            class="input"
            type="text"
            inputmode="decimal"
            autocomplete="off"
            placeholder="36,6"
            aria-invalid={Boolean(errors.temperature)}
            bind:value={temperature}
          />
          {#if errors.temperature}<span class="field-error">{errors.temperature}</span>{/if}
        </div>

        <div class="field checkbox-field">
          <label class="checkbox">
            <input type="checkbox" bind:checked={sentHome} />
            <span>{t("form.sentHome")}</span>
          </label>
        </div>
      </div>
      <div class="field">
        <ChipListInput
          inputId="modal-first-aid"
          inputLabel={t("form.firstAidInput")}
          placeholder={t("field.firstAid")}
          values={firstAid}
          bind:draft={firstAidDraft}
          onAdd={addFirstAid}
          onRemove={removeFirstAid}
          fetchSuggestions={(query) => searchDictionary("first_aid", query)}
        />
      </div>
      <div class="grid">
        <DictionaryField
          kind="diagnosis"
          label={t("field.diagnosis")}
          inputId="modal-diagnosis"
          value={diagnosis}
          placeholder={t("common.optional")}
          onInput={(value) => (diagnosis = value)}
        />
        <DictionaryField
          kind="note"
          label={t("field.note")}
          inputId="modal-note"
          value={note}
          placeholder={t("common.optional")}
          onInput={(value) => (note = value)}
        />
      </div>

      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={onClose}>{t("common.cancel")}</button>
        <button type="submit" class="btn btn-primary" disabled={saving}>
          {saving ? t("common.saving") : t("common.save")}
        </button>
      </div>
    </form>
  </div>
</div>

{#if cardModalMode}
  <div class="overlay nested-overlay" role="presentation">
    <div
      class="modal card card-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="card-form-title"
    >
      <StudentCardForm
        mode={cardModalMode}
        card={cardModalCard}
        title={t("form.studentCardTitle")}
        onSaved={handleCardSaved}
        onCancel={closeCardModal}
        {onToast}
      />
    </div>
  </div>
{/if}

<style>
  /* Общие оверлеи, диалог и кнопки — в src/app.css; здесь только размер формы. */
  .modal {
    width: min(720px, 100%);
    max-height: min(88vh, 900px);
    overflow-y: auto;
  }

  .modal-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
  }

  .modal-head h2 {
    margin: 0;
  }

  .open-card {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .open-card .glyph {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    font-size: 14px;
    line-height: 1;
  }

  .nested-overlay {
    z-index: 70;
  }

  .card-modal {
    width: min(720px, 100%);
    max-height: min(88vh, 900px);
    overflow-y: auto;
  }

  .required {
    color: var(--error);
  }

  /* Раньше воздух между блоками давали подзаголовки групп. Теперь его задаёт
     единый шаг, иначе температура и первая помощь слипаются. */
  form > * + * {
    margin-top: 16px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px 18px;
  }

  .field-narrow {
    max-width: 180px;
  }

  .field-issued {
    max-width: 480px;
  }

  .medications-field {
    margin-top: 16px;
  }

  .checkbox-field {
    align-self: end;
    padding-bottom: 10px;
  }

  .checkbox {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    cursor: pointer;
  }

  .checkbox input {
    width: 18px;
    height: 18px;
    accent-color: var(--action-blue);
    cursor: pointer;
  }
</style>
