<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import { untrack } from "svelte";
  import {
    deleteDictionaryEntry,
    listDictionary,
    renameDictionaryEntry,
    type DictKind,
    type DictionaryRow,
  } from "../api";

  interface Props {
    kind: DictKind;
    title: string;
    hint: string;
    emptyText: string;
    visible: boolean;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { kind, title, hint, emptyText, visible, onToast }: Props = $props();

  let rows = $state<DictionaryRow[]>([]);
  let loading = $state(false);
  let editingId = $state<number | null>(null);
  let editName = $state("");
  let editError = $state("");
  let deleting = $state<DictionaryRow | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (!visible) return;
    untrack(() => void reload());
  });

  async function reload() {
    loading = true;
    try {
      rows = await listDictionary(kind);
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  function startEdit(row: DictionaryRow) {
    editingId = row.id;
    editName = row.name;
    editError = "";
  }

  async function save(row: DictionaryRow) {
    if (busy) return;
    editError = "";
    if (!editName.trim()) {
      editError = t("dict.errEmpty");
      return;
    }
    busy = true;
    try {
      await renameDictionaryEntry(kind, row.id, editName.trim());
      editingId = null;
      onToast(t("dict.updated"), "success");
      await reload();
    } catch (error) {
      editError = String(error);
    } finally {
      busy = false;
    }
  }

  async function confirmDelete() {
    if (!deleting || busy) return;
    busy = true;
    try {
      await deleteDictionaryEntry(kind, deleting.id);
      deleting = null;
      onToast(t("dict.deleted"), "success");
      await reload();
    } catch (error) {
      deleting = null;
      onToast(String(error), "error");
    } finally {
      busy = false;
    }
  }
</script>

<section class="card section-card" aria-labelledby={`${kind}-title`}>
  <header class="section-head">
    <div class="section-title">
      <h2 id={`${kind}-title`}>{title}</h2>
      <span class="muted">{t("dict.total", { count: rows.length })}</span>
    </div>
    <p class="muted section-hint">{hint}</p>
  </header>

  <table class="table">
    <thead>
      <tr>
        <th>{t("dict.colValue")}</th>
        <th class="numeric">{t("dict.colDispensing")}</th>
        <th><span class="visually-hidden">{t("common.actions")}</span></th>
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row.id)}
        {#if editingId === row.id}
          <tr class="editing-row">
            <td colspan="3">
              <div class="inline-form">
                <input class="input" aria-label={t("field.dictionaryValue")} bind:value={editName} />
                <button
                  type="button"
                  class="btn btn-sm btn-primary"
                  disabled={busy}
                  onclick={() => void save(row)}
                >
                  {t("common.save")}
                </button>
                <button
                  type="button"
                  class="btn btn-sm btn-secondary"
                  onclick={() => (editingId = null)}
                >
                  {t("common.cancel")}
                </button>
              </div>
              {#if editError}<span class="field-error">{editError}</span>{/if}
            </td>
          </tr>
        {:else}
          <tr>
            <td>{row.name}</td>
            <td class="numeric">{row.usage_count}</td>
            <td class="actions">
              <button
                type="button"
                class="btn btn-sm btn-secondary"
                onclick={() => startEdit(row)}
              >
                {t("common.rename")}
              </button>
              <button
                type="button"
                class="btn btn-sm btn-link-danger"
                onclick={() => (deleting = row)}
              >
                {t("common.delete")}
              </button>
            </td>
          </tr>
        {/if}
      {:else}
        <tr>
          <td colspan="3" class="empty-note">
            {loading ? t("common.loading") : emptyText}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</section>

{#if deleting}
  <div class="overlay" role="presentation">
    <div class="modal card" role="dialog" aria-modal="true" aria-labelledby={`delete-${kind}-title`}>
      <h2 id={`delete-${kind}-title`}>{t("dict.deleteValueTitle")}</h2>
      <p class="muted">
        {t("dict.deleteValueBody", { name: deleting.name })}
      </p>
      <div class="modal-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (deleting = null)}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          class="btn btn-danger"
          disabled={busy}
          onclick={() => void confirmDelete()}
        >
          {busy ? t("common.deleting") : t("common.delete")}
        </button>
      </div>
    </div>
  </div>
{/if}


