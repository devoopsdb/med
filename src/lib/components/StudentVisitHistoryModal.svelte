<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import { listDispensings, type DispensingRecord } from "../api";
  import { formatIssuedDisplay } from "../dates";
  import { t } from "../i18n/index.svelte";

  interface Props {
    studentId: number;
    studentName: string;
    onClose: () => void;
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { studentId, studentName, onClose, onToast }: Props = $props();

  const RECENT_LIMIT = 3;
  const PAGE_SIZE = 50;

  let phase = $state<"recent" | "full">("recent");
  let items = $state<DispensingRecord[]>([]);
  let total = $state(0);
  let loading = $state(false);

  $effect(() => {
    untrack(() => void loadRecent());
  });

  async function loadRecent() {
    loading = true;
    try {
      const response = await listDispensings({
        student_id: studentId,
        limit: RECENT_LIMIT,
        offset: 0,
      });
      items = response.items;
      total = response.total;
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  async function openFullHistory() {
    if (loading) return;
    loading = true;
    try {
      const response = await listDispensings({
        student_id: studentId,
        limit: PAGE_SIZE,
        offset: 0,
      });
      items = response.items;
      total = response.total;
      phase = "full";
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  async function loadMore() {
    if (loading) return;
    loading = true;
    try {
      const response = await listDispensings({
        student_id: studentId,
        limit: PAGE_SIZE,
        offset: items.length,
      });
      items = [...items, ...response.items];
      total = response.total;
    } catch (error) {
      onToast(String(error), "error");
    } finally {
      loading = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") onClose();
  }

  function onOverlayClick(event: MouseEvent) {
    if (event.target === event.currentTarget) onClose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay" role="presentation" onclick={onOverlayClick}>
  <div
    class="modal card history-modal"
    role="dialog"
    aria-modal="true"
    aria-labelledby="visit-history-title"
  >
    <header class="history-head">
      <div>
        <h2 id="visit-history-title">
          {phase === "recent" ? t("card.visitsTitle") : t("card.historyTitle")}
        </h2>
        <p class="muted history-subtitle">
          <span>{studentName}</span>
          <span>{t("card.historyTotal", { count: total })}</span>
        </p>
      </div>
      <button
        type="button"
        class="btn btn-secondary"
        aria-label={t("common.close")}
        onclick={onClose}
      >
        ×
      </button>
    </header>

    <div class="table-scroll">
      <table class="table">
        <thead>
          <tr>
            <th>{t("journal.colDateTime")}</th>
            <th>{t("journal.colMedications")}</th>
            <th>{t("journal.colFirstAid")}</th>
            <th>{t("journal.colDiagnosis")}</th>
            <th>{t("journal.colNote")}</th>
            <th>{t("journal.colHome")}</th>
          </tr>
        </thead>
        <tbody>
          {#each items as visit (visit.id)}
            <tr>
              <td class="nowrap">{formatIssuedDisplay(visit.issued_at)}</td>
              <td>
                <div class="chips">
                  {#each visit.medications as line (line.medication_id)}
                    <span class="chip">{line.name} × {line.quantity}</span>
                  {:else}
                    <span class="empty-cell">{t("card.emptyValue")}</span>
                  {/each}
                </div>
              </td>
              <td>
                <div class="chips">
                  {#each visit.first_aid as value (value)}
                    <span class="chip">{value}</span>
                  {:else}
                    <span class="empty-cell">{t("card.emptyValue")}</span>
                  {/each}
                </div>
              </td>
              <td>{visit.diagnosis_name ?? t("card.emptyValue")}</td>
              <td>{visit.note_name ?? t("card.emptyValue")}</td>
              <td>
                {#if visit.sent_home}
                  <span
                    class="glyph-mark"
                    role="img"
                    aria-label={t("journal.colHome")}
                    title={t("journal.colHome")}
                  >
                    <span class="glyph" aria-hidden="true">🏠</span>
                  </span>
                {/if}
              </td>
            </tr>
          {:else}
            <tr>
              <td colspan="6" class="empty-note">
                {loading ? t("common.loading") : t("card.noVisits")}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>

    {#if phase === "recent" && total > items.length}
      <div class="history-foot">
        <button
          type="button"
          class="btn btn-secondary"
          disabled={loading}
          onclick={() => void openFullHistory()}
        >
          {t("card.fullHistory")}
        </button>
      </div>
    {:else if phase === "full" && items.length < total}
      <div class="history-foot">
        <button
          type="button"
          class="btn btn-secondary"
          disabled={loading}
          onclick={() => void loadMore()}
        >
          {loading ? t("common.loading") : t("journal.loadMore")}
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .history-modal {
    width: min(1100px, 100%);
    max-height: 85vh;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }

  .history-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  .history-head h2 {
    margin: 0 0 4px;
  }

  .history-subtitle {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    margin: 0;
  }

  .table-scroll {
    overflow: auto;
    min-height: 0;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    font-size: 14px;
    white-space: nowrap;
  }

  .empty-cell {
    color: var(--ink-secondary);
  }

  .nowrap {
    white-space: nowrap;
  }

  .glyph-mark {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .glyph {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    font-size: 14px;
    line-height: 1;
  }

  .history-foot {
    display: flex;
    justify-content: center;
  }
</style>
