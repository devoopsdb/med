<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import ChipListInput from "./ChipListInput.svelte";
  import DatePicker from "./DatePicker.svelte";
  import DictionaryField from "./DictionaryField.svelte";
  import {
    createStudent,
    searchDictionary,
    updateStudentCard,
    type SaveStudentCardInput,
    type StudentCard,
  } from "../api";
  import { parseDisplayDate, todayIso } from "../dates";
  import { t } from "../i18n/index.svelte";

  interface Props {
    mode: "create" | "edit";
    card?: StudentCard;
    onSaved: (card: StudentCard, mode: "create" | "edit") => void;
    onCancel: () => void;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { mode, card, onSaved, onCancel, onToast }: Props = $props();

  const initial = untrack(() => ({
    fullName: card?.full_name ?? "",
    birthDate: card?.birth_date ?? "",
    grade: card?.grade_name ?? "",
    comment: card?.comment ?? "",
    illnesses: card ? [...card.illnesses] : [],
    allergies: card ? [...card.allergies] : [],
  }));

  let fullName = $state(initial.fullName);
  let birthDate = $state(initial.birthDate);
  let grade = $state(initial.grade);
  let comment = $state(initial.comment);
  let illnesses = $state<string[]>(initial.illnesses);
  let allergies = $state<string[]>(initial.allergies);
  let illnessDraft = $state("");
  let allergyDraft = $state("");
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
    if (Object.keys(next).length > 0) return;

    const input: SaveStudentCardInput = {
      full_name: displayValue(fullName),
      birth_date: birthDate || null,
      grade: displayValue(grade),
      comment: comment.trim() || null,
      illnesses: withDraft(illnesses, illnessDraft),
      allergies: withDraft(allergies, allergyDraft),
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
    {mode === "edit" ? t("card.editTitle") : t("card.createTitle")}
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

  .form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
  }
</style>
