<script lang="ts">
  import {
    LOCALES,
    getLocale,
    setLocale,
    t,
    type Locale,
    type MessageKey,
  } from "../i18n/index.svelte";

  interface Props {
    /**
     * Вызывается до смены языка: сохранение выбора — забота вызывающего.
     * Ждём его намеренно: подписи корзин, дней недели и категории «не указан»
     * приходят с бэкенда, и перезапрос должен видеть уже новый язык.
     */
    onChange?: (locale: Locale) => void | Promise<void>;
  }

  let { onChange }: Props = $props();

  // Код латиницей понятен на любом языке, поэтому сам сегмент не переводится.
  const CODES: Record<Locale, string> = { az: "AZ", ru: "RU", en: "EN" };

  // Развёрнутые названия нужны скринридеру: «AZ» он прочитает как буквы.
  const NAMES: Record<Locale, MessageKey> = {
    az: "lang.az",
    ru: "lang.ru",
    en: "lang.en",
  };

  let current = $derived(getLocale());
  let buttons: HTMLButtonElement[] = $state([]);

  async function select(locale: Locale) {
    await onChange?.(locale);
    setLocale(locale);
  }

  /** Стрелки переводят выбор на соседний язык и переносят фокус. */
  function move(step: number) {
    const index = LOCALES.indexOf(current);
    const next = (index + step + LOCALES.length) % LOCALES.length;
    void select(LOCALES[next]);
    buttons[next]?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "ArrowRight") {
      event.preventDefault();
      move(1);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      move(-1);
    }
  }
</script>

<div class="lang-switch" role="radiogroup" aria-label={t("lang.aria")}>
  {#each LOCALES as locale, index (locale)}
    <button
      type="button"
      role="radio"
      class="lang-segment"
      class:active={locale === current}
      aria-checked={locale === current}
      aria-label={t(NAMES[locale])}
      bind:this={buttons[index]}
      onclick={() => void select(locale)}
      onkeydown={onKeydown}
    >
      {CODES[locale]}
    </button>
  {/each}
</div>

<style>
  .lang-switch {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
    padding: 2px;
    border-radius: var(--radius-pill);
    background: rgba(255, 255, 255, 0.14);
  }

  .lang-segment {
    min-width: 34px;
    height: 28px;
    padding: 0 8px;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.02em;
    line-height: 1;
    color: #cccccc;
    border-radius: var(--radius-pill);
    transition:
      color 120ms ease,
      background-color 120ms ease;
  }

  .lang-segment:hover {
    color: var(--white);
  }

  .lang-segment.active {
    color: var(--surface-black);
    background: var(--link-dark);
  }

  .lang-segment:focus-visible {
    outline: 2px solid var(--link-dark);
    outline-offset: 2px;
  }
</style>
