<script lang="ts">
  import { searchDictionary, type DictKind } from "../api";
  import AutocompleteInput from "./AutocompleteInput.svelte";

  interface Props {
    kind: DictKind;
    value: string;
    onInput: (value: string) => void;
    label: string;
    placeholder?: string;
    inputId?: string;
    invalid?: boolean;
    required?: boolean;
  }

  let {
    kind,
    value,
    onInput,
    label,
    placeholder = "",
    inputId,
    invalid = false,
    required = false,
  }: Props = $props();
</script>

<div class="field">
  <label class="field-label" for={inputId}>
    {label}{#if required}<span class="required"> *</span>{/if}
  </label>
  <AutocompleteInput
    {inputId}
    {value}
    {placeholder}
    ariaLabel={label}
    {invalid}
    fetchSuggestions={(query) => searchDictionary(kind, query)}
    {onInput}
  />
</div>

<style>
  .required {
    color: var(--error);
  }
</style>

