<script lang="ts">
  import { floating } from "../floating";

  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  interface Props {
    value: string;
    fetchSuggestions: (query: string) => Promise<string[]>;
    onInput: (value: string) => void;
    onSelect?: (value: string) => void;
    /**
     * Необязательный обработчик Enter для полей-наборов: получает введённый
     * текст, когда он совпадает с подсвеченной подсказкой или список закрыт.
     * Иначе Enter применяет подсказку.
     */
    onEnter?: (value: string) => void;
    placeholder?: string;
    inputId?: string;
    invalid?: boolean;
    ariaLabel?: string;
  }

  let {
    value,
    fetchSuggestions,
    onInput,
    onSelect,
    onEnter,
    placeholder = "",
    inputId,
    invalid = false,
    ariaLabel,
  }: Props = $props();

  let open = $state(false);
  let items = $state<string[]>([]);
  let activeIndex = $state(-1);
  let inputEl = $state<HTMLInputElement | null>(null);
  let root: HTMLDivElement | undefined = $state();
  let requestSeq = 0;

  const normalizeEntry = (value: string) =>
    value.trim().replace(/\s+/g, " ").toLowerCase();

  let instanceId = 0;
  const listId = `autocomplete-list-${(instanceId = Math.floor(Math.random() * 1e9))}`;

  async function refresh(query: string) {
    const seq = ++requestSeq;
    try {
      const result = await fetchSuggestions(query);
      if (seq !== requestSeq) return;
      items = result;
      activeIndex = result.length > 0 ? 0 : -1;
      open = result.length > 0;
    } catch {
      if (seq !== requestSeq) return;
      items = [];
      activeIndex = -1;
      open = false;
    }
  }

  function choose(item: string) {
    onInput(item);
    onSelect?.(item);
    open = false;
    activeIndex = -1;
    inputEl?.focus();
  }

  function handleInput(event: Event) {
    const next = (event.currentTarget as HTMLInputElement).value;
    onInput(next);
    void refresh(next);
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (!open) {
        void refresh(value);
        return;
      }
      if (items.length > 0) {
        activeIndex = Math.min(activeIndex + 1, items.length - 1);
      }
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) {
        void refresh(value);
        return;
      }
      if (items.length > 0) {
        activeIndex = Math.max(activeIndex - 1, 0);
      }
    } else if (event.key === "Enter") {
      if (onEnter) {
        // Поле-набор не отправляет форму никогда: Enter либо применяет
        // подсказку, либо добавляет значение.
        event.preventDefault();
        const typed = normalizeEntry(value);
        const highlighted =
          open && activeIndex >= 0 ? items[activeIndex] : undefined;
        if (highlighted && typed !== "" && normalizeEntry(highlighted) !== typed) {
          choose(highlighted);
        } else if (typed !== "") {
          onEnter(value);
          open = false;
          activeIndex = -1;
        }
        return;
      }
      if (open && activeIndex >= 0 && items[activeIndex]) {
        event.preventDefault();
        choose(items[activeIndex]);
      }
    } else if (event.key === "Escape") {
      if (open) {
        event.preventDefault();
        open = false;
        activeIndex = -1;
      }
    } else if (event.key === "Tab") {
      open = false;
    }
  }

  $effect(() => {
    if (!open || activeIndex < 0) return;
    const option = document.getElementById(`${listId}-option-${activeIndex}`);
    option?.scrollIntoView?.({ block: "nearest" });
  });
</script>

<div class="autocomplete" bind:this={root}>
  <input
    bind:this={inputEl}
    id={inputId}
    class="input"
    type="text"
    role="combobox"
    autocomplete="off"
    spellcheck="false"
    {placeholder}
    aria-label={ariaLabel}
    aria-autocomplete="list"
    aria-expanded={open}
    aria-controls={listId}
    aria-activedescendant={open && activeIndex >= 0
      ? `${listId}-option-${activeIndex}`
      : undefined}
    aria-invalid={invalid}
    {value}
    oninput={handleInput}
    onfocus={() => void refresh(value)}
    onblur={() => {
      open = false;
      activeIndex = -1;
    }}
    onkeydown={handleKeydown}
  />
  {#if open && items.length > 0}
    <div
      class="menu"
      id={listId}
      role="listbox"
      use:floating={{ anchor: root, gap: 4, maxHeight: 260, matchWidth: true }}
    >
      {#each items as item, index (item)}
        <button
          type="button"
          class="option"
          class:active={index === activeIndex}
          id={`${listId}-option-${index}`}
          role="option"
          aria-selected={index === activeIndex}
          onmousedown={(event) => {
            event.preventDefault();
            choose(item);
          }}
          onmouseenter={() => (activeIndex = index)}
        >
          {item}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .autocomplete {
    position: relative;
    min-width: 0;
  }

  .menu {
    position: fixed;
    z-index: 40;
    max-height: 260px;
    overflow-y: auto;
    padding: 6px;
    background: var(--white);
    border: 1px solid var(--border);
    border-radius: var(--radius-input);
  }

  .option {
    display: block;
    width: 100%;
    padding: 8px 12px;
    border-radius: 8px;
    text-align: left;
    font-size: 14px;
    color: var(--ink);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .option:hover,
  .option.active {
    background: var(--surface-muted);
  }
</style>
