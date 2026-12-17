<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import ChipListInput from "./ChipListInput.svelte";
  import DatePicker from "./DatePicker.svelte";
  import DictionaryField from "./DictionaryField.svelte";
  import {
    createStudent,
    searchDictionary,
    updateStudentCard,
    type SaveStudentCardInput,
    type StudentCard,
    type StudentVaccination,
  } from "../api";
  import { formatDisplayDate, parseDisplayDate, todayIso } from "../dates";
  import { t } from "../i18n/index.svelte";

  interface Props {
    mode: "create" | "edit";
    card?: StudentCard;
    title?: string;
    onSaved: (card: StudentCard, mode: "create" | "edit") => void;
    onCancel: () => void;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { mode, card, title, onSaved, onCancel, onToast }: Props = $props();

  const initial = untrack(() => ({
    fullName: card?.full_name ?? "",
    birthDate: card?.birth_date ?? "",
    grade: card?.grade_name ?? "",
    comment: card?.comment ?? "",
    illnesses: card ? [...card.illnesses] : [],
    allergies: card ? [...card.allergies] : [],
    vaccinations: card ? card.vaccinations.map((item) => ({ ...item })) : [],
  }));

  let fullName = $state(initial.fullName);
  let birthDate = $state(initial.birthDate);
  let grade = $state(initial.grade);
  let comment = $state(initial.comment);
  let illnesses = $state<string[]>(initial.illnesses);
  let allergies = $state<string[]>(initial.allergies);
  let vaccinations = $state<StudentVaccination[]>(initial.vaccinations);
  let illnessDraft = $state("");
  let allergyDraft = $state("");
  let vaccinationName = $state("");
  let vaccinationDate = $state("");
  let vaccinationDateError = $state<string | undefined>();
  let vaccinationError = $state<string | undefined>();
  let errors = $state<{ full?: string; birthDate?: string }>({});
  let birthDateError = $state<string | undefined>();
  let saving = $state(false);

  const normalize = (value: string) =>
    value.trim().replace(/\s+/g, " ").toLowerCase();

  function displayValue(value: string): string {
    return value.trim().replace(/\s+/g, " ");
  }

  function addIllness(value: string) {
    const display = displayValue(value);
    if (!display) return;
    if (illnesses.some((item) => normalize(item) === normalize(display))) return;
    illnesses = [...illnesses, display];
  }

  function removeIllness(value: string) {
    illnesses = illnesses.filter((item) => item !== value);
  }

  function addAllergy(value: string) {
    const display = displayValue(value);
    if (!display) return;
    if (allergies.some((item) => normalize(item) === normalize(display))) return;
    allergies = [...allergies, display];
  }

  function removeAllergy(value: string) {
    allergies = allergies.filter((item) => item !== value);
  }

  function withDraft(values: string[], draft: string): string[] {
    const display = displayValue(draft);
    if (!display) return values;
    if (values.some((item) => normalize(item) === normalize(display))) return values;
    return [...values, display];
  }

  function readVaccinationDraft(): { entry?: StudentVaccination; error?: string } {
    const name = displayValue(vaccinationName);
    if (!name && !vaccinationDate && !vaccinationDateError) return {};
    if (!name) return { error: t("card.errVaccinationName") };
    if (vaccinationDateError) return { error: vaccinationDateError };
    return {
      entry: { name, performed_on: vaccinationDate || null },
    };
  }

  function appendVaccination(
    list: StudentVaccination[],
    entry: StudentVaccination,
  ): StudentVaccination[] {
    const exists = list.some(
      (item) =>
        normalize(item.name) === normalize(entry.name) &&
        item.performed_on === entry.performed_on,
    );
    return exists ? list : [...list, entry];
  }

  function addVaccination() {
    const parsed = readVaccinationDraft();
    if (parsed.error) {
      vaccinationError = parsed.error;
      return;
    }
    const entry = parsed.entry;
    if (!entry) return;
    vaccinations = appendVaccination(vaccinations, entry);
    vaccinationName = "";
    vaccinationDate = "";
    vaccinationDateError = undefined;
    vaccinationError = undefined;
  }

  function applyVaccinationDate(iso: string) {
    vaccinationDate = iso;
    vaccinationDateError = iso > todayIso() ? t("card.errVaccinationDateFuture") : undefined;
    vaccinationError = undefined;
  }

  function trackVaccinationDateRaw(raw: string) {
    const trimmed = raw.trim();
    if (!trimmed) {
      vaccinationDate = "";
      vaccinationDateError = undefined;
      vaccinationError = undefined;
      return;
    }
    const iso = parseDisplayDate(trimmed);
    if (!iso) {
      vaccinationDate = "";
      vaccinationDateError = t("card.errVaccinationDate");
      vaccinationError = undefined;
      return;
    }
    applyVaccinationDate(iso);
  }

  function clearVaccinationDate() {
    vaccinationDate = "";
    vaccinationDateError = undefined;
    vaccinationError = undefined;
  }

  function removeVaccination(index: number) {
    vaccinations = vaccinations.filter((_, position) => position !== index);
    vaccinationError = undefined;
  }

  function formatVaccination(vaccination: StudentVaccination): string {
    return vaccination.performed_on
      ? `${vaccination.name} — ${formatDisplayDate(vaccination.performed_on)}`
      : vaccination.name;
  }

  function applyBirthDate(iso: string) {
    birthDate = iso;
    birthDateError = iso > todayIso() ? t("card.errBirthDateFuture") : undefined;
  }

  function trackBirthDateRaw(raw: string) {
    const trimmed = raw.trim();
    if (!trimmed) {
      birthDate = "";
      birthDateError = undefined;
      return;
    }
    const iso = parseDisplayDate(trimmed);
    if (!iso) {
      birthDateError = t("card.errBirthDate");
      return;
    }
    applyBirthDate(iso);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;

    const next: { full?: string; birthDate?: string } = {};
    if (!fullName.trim()) next.full = t("form.errName");
    if (birthDateError) {
      next.birthDate = birthDateError;
    } else if (birthDate) {
      if (!/^\d{4}-\d{2}-\d{2}$/.test(birthDate)) {
        next.birthDate = t("card.errBirthDate");
      } else if (birthDate > todayIso()) {
        next.birthDate = t("card.errBirthDateFuture");
      }
    }
    errors = next;
    const parsedVaccination = readVaccinationDraft();
    if (parsedVaccination.error) {
      vaccinationError = parsedVaccination.error;
      return;
    }
    vaccinationError = undefined;
    if (Object.keys(next).length > 0) return;

    const vaccinationsForSave = parsedVaccination.entry
      ? appendVaccination(vaccinations, parsedVaccination.entry)
      : vaccinations;
    const input: SaveStudentCardInput = {
      full_name: displayValue(fullName),
      birth_date: birthDate || null,
      grade: displayValue(grade),
      comment: comment.trim() || null,
      illnesses: withDraft(illnesses, illnessDraft),
      allergies: withDraft(allergies, allergyDraft),
      vaccinations: vaccinationsForSave,
    };

    saving = true;
    try {
      const saved =
        mode === "edit" && card
          ? await updateStudentCard(card.student_id, input)
          : await createStudent(input);
      onToast(mode === "edit" ? t("card.saved") : t("card.created"), "success");
      onSaved(saved, mode);
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      saving = false;
    }
  }
</script>

<form class="card-form" novalidate onsubmit={submit}>
  <h2 id="card-form-title">
    {title ?? (mode === "edit" ? t("card.editTitle") : t("card.createTitle"))}
  </h2>

  <div class="field">
    <label class="field-label" for="card-full-name">{t("field.fullName")}</label>
    <input
      id="card-full-name"
      class="input"
      type="text"
      autocomplete="off"
      placeholder={t("field.fullNamePlaceholder")}
      aria-invalid={Boolean(errors.full)}
      bind:value={fullName}
    />
    {#if errors.full}<span class="field-error">{errors.full}</span>{/if}
  </div>

  <div class="field">
    <label class="field-label" for="card-birth-date">{t("field.birthDate")}</label>
    <div class="date-row">
      <DatePicker
        id="card-birth-date"
        value={birthDate}
        ariaLabel={t("field.birthDate")}
        invalid={Boolean(errors.birthDate)}
        onSelect={applyBirthDate}
        onRawInput={trackBirthDateRaw}
      />
      {#if birthDate}
        <button
          type="button"
          class="btn btn-secondary clear-date"
          aria-label={t("card.clearBirthDate")}
          onclick={() => {
            birthDate = "";
            birthDateError = undefined;
            errors = { ...errors, birthDate: undefined };
          }}
        >
          ×
        </button>
      {/if}
    </div>
    {#if errors.birthDate}<span class="field-error">{errors.birthDate}</span>{/if}
  </div>

  <DictionaryField
    kind="grade"
    label={t("field.grade")}
    inputId="card-grade"
    value={grade}
    placeholder={t("field.gradePlaceholder")}
    onInput={(value) => (grade = value)}
  />

  <div class="field">
    <span class="field-label">{t("card.illnesses")}</span>
    <ChipListInput
      values={illnesses}
      bind:draft={illnessDraft}
      fetchSuggestions={(query) => searchDictionary("illness", query)}
      onAdd={addIllness}
      onRemove={removeIllness}
      inputId="card-illness"
      inputLabel={t("card.illnesses")}
      placeholder={t("card.illnessesPlaceholder")}
    />
  </div>

  <div class="field">
    <span class="field-label">{t("card.allergies")}</span>
    <ChipListInput
      values={allergies}
      bind:draft={allergyDraft}
      fetchSuggestions={(query) => searchDictionary("allergy", query)}
      onAdd={addAllergy}
      onRemove={removeAllergy}
      inputId="card-allergy"
      inputLabel={t("card.allergies")}
      placeholder={t("card.allergiesPlaceholder")}
    />
  </div>

  <div class="field">
    <span class="field-label">{t("card.vaccinations")}</span>
    <div class="vaccination-add">
      <div>
        <label class="visually-hidden" for="card-vaccination-name">
          {t("card.vaccinationName")}
        </label>
        <AutocompleteInput
          inputId="card-vaccination-name"
          value={vaccinationName}
          placeholder={t("card.vaccinationNamePlaceholder")}
          ariaLabel={t("card.vaccinationName")}
          fetchSuggestions={(query) => searchDictionary("vaccination", query)}
          onInput={(value) => {
            vaccinationName = value;
            vaccinationError = undefined;
          }}
        />
      </div>
      <div class="vaccination-date">
        <label class="visually-hidden" for="card-vaccination-date">
          {t("card.vaccinationDate")}
        </label>
        <DatePicker
          id="card-vaccination-date"
          value={vaccinationDate}
          ariaLabel={t("card.vaccinationDate")}
          invalid={Boolean(vaccinationError || vaccinationDateError)}
          onSelect={applyVaccinationDate}
          onRawInput={trackVaccinationDateRaw}
        />
        {#if vaccinationDate || vaccinationDateError}
          <button
            type="button"
            class="btn btn-secondary clear-date"
            aria-label={t("card.clearVaccinationDate")}
            onclick={clearVaccinationDate}
          >
            ×
          </button>
        {/if}
      </div>
      <button
        type="button"
        class="btn btn-secondary"
        aria-label={t("card.addVaccination")}
        onclick={addVaccination}
      >
        {t("common.add")}
      </button>
    </div>
    {#if vaccinationError}<span class="field-error">{vaccinationError}</span>{/if}
    {#if vaccinations.length > 0}
      <ul class="vaccination-list">
        {#each vaccinations as vaccination, index (index)}
          <li class="vaccination-chip">
            <span>{formatVaccination(vaccination)}</span>
            <button
              type="button"
              class="vaccination-remove"
              aria-label={t("card.removeVaccination", { value: vaccination.name })}
              onclick={() => removeVaccination(index)}
            >
              ×
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>

  <div class="field">
    <label class="field-label" for="card-comment">{t("field.comment")}</label>
    <textarea id="card-comment" class="input comment-input" rows="4" bind:value={comment}></textarea>
  </div>

  <div class="form-actions">
    <button type="button" class="btn btn-secondary" onclick={onCancel} disabled={saving}>
      {t("common.cancel")}
    </button>
    <button type="submit" class="btn btn-primary" disabled={saving}>
      {saving ? t("common.saving") : t("common.save")}
    </button>
  </div>
</form>

<style>
  .card-form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }

  .date-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .clear-date {
    padding-inline: 10px;
  }

  .comment-input {
    min-height: 96px;
    resize: vertical;
    font: inherit;
    padding-top: 8px;
    padding-bottom: 8px;
  }

  .vaccination-add {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 8px;
    align-items: center;
  }

  .vaccination-date {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .vaccination-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .vaccination-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px 3px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    font-size: 14px;
  }

  .vaccination-remove {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    color: var(--ink-secondary);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
</style>
