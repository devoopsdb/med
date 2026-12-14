<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import type { CreateMedicationLine } from "../api";

  interface Props {
    lines: CreateMedicationLine[];
    fetchSuggestions: (query: string) => Promise<string[]>;
    onAdd: (line: CreateMedicationLine) => void;
    onChangeQuantity: (index: number, quantity: number) => void;
    onRemove: (index: number) => void;
    draftName?: string;
    draftQuantity?: string;
    invalid?: boolean;
  }

  let {
    lines,
    fetchSuggestions,
    onAdd,
    onChangeQuantity,
    onRemove,
    draftName = $bindable(""),
    draftQuantity = $bindable("1"),
    invalid = false,
  }: Props = $props();

  const normalize = (value: string) =>
    value.trim().replace(/\s+/g, " ").toLowerCase();

  function parseQuantity(value: string): number | null {
    const text = value.trim();
    if (!/^\d+$/.test(text)) return null;
    const quantity = Number(text);
    return quantity >= 1 ? quantity : null;
  }

  function commit() {
    const display = draftName.trim().replace(/\s+/g, " ");
    if (!display) {
      return;
    }
    const quantity = parseQuantity(draftQuantity);
    if (quantity === null) {
      // Количество проверит форма при сохранении: не подменяем ввод молча.
      return;
    }
    if (lines.some((line) => normalize(line.medication_name) === normalize(display))) {
      // Повтор не добавляем: количество правят у существующей строки.
      return;
    }
    onAdd({ medication_name: display, quantity });
    draftName = "";
    draftQuantity = "1";
  }

  function readValue(event: Event): string {
    return (event.currentTarget as HTMLInputElement).value;
  }
</script>

<div class="medications">
  {#if lines.length > 0}
    <ul class="lines">
      {#each lines as line, index (normalize(line.medication_name))}
        <li class="line">
          <span class="line-name">{line.medication_name}</span>
          <input
            class="input line-quantity"
            type="text"
            inputmode="numeric"
            aria-label={t("field.quantityAria", { medication: line.medication_name })}
            value={line.quantity}
            oninput={(event) => {
              const parsed = parseQuantity(readValue(event));
              if (parsed !== null) onChangeQuantity(index, parsed);
            }}
          />
          <span class="times">{t("common.pcs")}</span>
          <button
            type="button"
            class="chip-remove"
            aria-label={t("field.removeMedication", { medication: line.medication_name })}
            onclick={() => onRemove(index)}
          >
            ×
          </button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="empty">{t("field.noMedications")}</p>
  {/if}

  <div class="add-row" class:invalid>
    <div class="add-name">
      <AutocompleteInput
        value={draftName}
        placeholder={t("field.medicationPlaceholder")}
        ariaLabel={t("field.medication")}
        {invalid}
        {fetchSuggestions}
        onInput={(value) => (draftName = value)}
        onSelect={(value) => (draftName = value)}
        onEnter={() => commit()}
      />
    </div>
    <input
      class="input add-quantity"
      type="text"
      inputmode="numeric"
      aria-label={t("field.quantity")}
      placeholder="1"
      bind:value={draftQuantity}
      onkeydown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          commit();
        }
      }}
    />
    <button type="button" class="btn btn-secondary add-button" onclick={commit}>
      {t("common.add")}
    </button>
  </div>
</div>

<style>
  .medications {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .lines {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-input);
    background: var(--surface-muted);
  }

  .line-name {
    flex: 1;
    font-size: 14px;
  }

  .line-quantity {
    width: 64px;
    text-align: right;
  }

  .times {
    color: var(--ink-secondary);
    font-size: 14px;
  }

  .add-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .add-row.invalid :global(.input) {
    border-color: var(--error);
  }

  .add-name {
    flex: 1;
  }

  .add-name :global(.autocomplete) {
    width: 100%;
  }

  .add-quantity {
    width: 72px;
    text-align: right;
  }

  .empty {
    margin: 0;
    color: var(--ink-secondary);
    font-size: 14px;
  }

  .chip-remove {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    color: var(--ink-secondary);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
  }

  .chip-remove:hover {
    background: var(--border);
    color: var(--ink);
  }
</style>
