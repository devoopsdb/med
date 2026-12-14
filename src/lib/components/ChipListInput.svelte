<script lang="ts">
  import AutocompleteInput from "./AutocompleteInput.svelte";
  import { t } from "../i18n/index.svelte";

  interface Props {
    values: string[];
    draft?: string;
    fetchSuggestions: (query: string) => Promise<string[]>;
    onAdd: (value: string) => void;
    onRemove: (value: string) => void;
    inputId?: string;
    inputLabel?: string;
    placeholder?: string;
  }

  let {
    values,
    draft = $bindable(""),
    fetchSuggestions,
    onAdd,
    onRemove,
    inputId,
    inputLabel = "",
    placeholder = "",
  }: Props = $props();

  const normalize = (value: string) =>
    value.trim().replace(/\s+/g, " ").toLowerCase();

  function commit() {
    const display = draft.trim().replace(/\s+/g, " ");
    if (!display) {
      draft = "";
      return;
    }
    if (values.some((item) => normalize(item) === normalize(display))) {
      // Повтор значения не добавляем; введённый текст остаётся в поле.
      return;
    }
    onAdd(display);
    draft = "";
  }
</script>

<div class="chips-input">
  <div class="chips-row">
    <AutocompleteInput
      {inputId}
      value={draft}
      placeholder={placeholder || t("field.startTyping")}
      ariaLabel={inputLabel || t("field.firstAid")}
      {fetchSuggestions}
      onInput={(value) => (draft = value)}
      onSelect={(value) => (draft = value)}
      onEnter={() => commit()}
    />
    <button
      type="button"
      class="btn btn-secondary chip-add"
      disabled={!draft.trim()}
      aria-label={t("field.addValue")}
      onclick={commit}
    >
      ✓
    </button>
  </div>

  {#if values.length > 0}
    <ul class="chips">
      {#each values as value (value)}
        <li class="chip">
          <span>{value}</span>
          <button
            type="button"
            class="chip-remove"
            aria-label={t("field.removeValue", { value })}
            onclick={() => onRemove(value)}
          >
            ×
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .chips-input {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .chips-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .chips-row :global(.autocomplete) {
    flex: 1;
  }

  .chip-add {
    min-width: 44px;
    padding-inline: 10px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 0;
    margin: 0;
    list-style: none;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px 3px 10px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    font-size: 14px;
  }

  .chip-remove {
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

  .chip-remove:hover {
    background: var(--border);
    color: var(--ink);
  }
</style>
