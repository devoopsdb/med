<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { t } from "../i18n/index.svelte";
  import type { DictionaryRowView } from "../dictionaryRow";

  interface Props {
    rows: DictionaryRowView[];
    nameLabel: string;
    loading: boolean;
    emptyText: string;
    /** Сообщение для пустого или пробельного имени: у ученика оно своё, у значения своё. */
    emptyError: string;
    onSave: (id: number, name: string) => Promise<void>;
    onDelete: (row: DictionaryRowView) => void;
  }

  let { rows, nameLabel, loading, emptyText, emptyError, onSave, onDelete }: Props = $props();

  let editingId = $state<number | null>(null);
  let editName = $state("");
  let editError = $state("");
  let saving = $state(false);

  // Справочник показывает только название и действия: счётчики выдач живут в
  // журнале и отчётах. Поэтому строка правки и пустое состояние занимают всю
  // ширину таблицы.
  const span = 2;

  function startEdit(row: DictionaryRowView) {
    editingId = row.id;
    editName = row.name;
    editError = "";
  }

  function cancelEdit() {
    editingId = null;
    editError = "";
  }

  async function save(row: DictionaryRowView) {
    if (saving) return;
    editError = "";
    const name = editName.trim();
    if (!name) {
      editError = emptyError;
      return;
    }
    saving = true;
    try {
      await onSave(row.id, name);
      editingId = null;
    } catch (error) {
      editError = String(error);
    } finally {
      saving = false;
    }
  }
</script>

<table class="table">
  <thead>
    <tr>
      <th>{nameLabel}</th>
      <th><span class="visually-hidden">{t("common.actions")}</span></th>
    </tr>
  </thead>
  <tbody>
    {#each rows as row (row.id)}
      {#if editingId === row.id}
        <tr class="editing-row">
          <td colspan={span}>
            <div class="inline-form">
              <input class="input" aria-label={nameLabel} bind:value={editName} />
              <button
                type="button"
                class="btn btn-sm btn-primary"
                disabled={saving}
                onclick={() => void save(row)}
              >
                {t("common.save")}
              </button>
              <button type="button" class="btn btn-sm btn-secondary" onclick={cancelEdit}>
                {t("common.cancel")}
              </button>
            </div>
            {#if editError}<span class="field-error">{editError}</span>{/if}
          </td>
        </tr>
      {:else}
        <tr>
          <td>{row.name}</td>
          <td class="actions">
            <button type="button" class="btn btn-sm btn-secondary" onclick={() => startEdit(row)}>
              {t("common.rename")}
            </button>
            <button type="button" class="btn btn-sm btn-link-danger" onclick={() => onDelete(row)}>
              {t("common.delete")}
            </button>
          </td>
        </tr>
      {/if}
    {:else}
      <tr>
        <td colspan={span} class="empty-note">
          {loading ? t("common.loading") : emptyText}
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .editing-row td {
    background: var(--white);
  }
</style>
