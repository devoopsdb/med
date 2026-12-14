<script lang="ts">
  /**
   * Баннер автообновления.
   *
   * Проверка и скачивание идут в фоне при запуске: пользователь продолжает
   * работать. Установка — только по нажатию: перезапуск посреди заполненной
   * формы потерял бы введённые данные, а смена версии схемы базы — ещё и
   * журнал, поэтому перед установкой делается резервная копия.
   */
  import { onMount } from "svelte";
  import { isTauri } from "@tauri-apps/api/core";
  import { check, type Update } from "@tauri-apps/plugin-updater";
  import { relaunch } from "@tauri-apps/plugin-process";
  import { backupDatabase } from "../api";
  import { t } from "../i18n/index.svelte";

  interface Props {
    onToast: (message: string, kind: "success" | "error") => void;
  }

  let { onToast }: Props = $props();

  type Phase = "downloading" | "ready" | "installing";

  let phase = $state<Phase>("downloading");
  let visible = $state(false);
  let version = $state("");
  let percent = $state(0);
  /** 0 — сервер не сообщил размер, показываем индикатор без процентов. */
  let total = $state(0);
  let installing = $state(false);

  /** Экземпляр `Update` не участвует в разметке, поэтому хранится без руны. */
  let pending: Update | null = null;

  onMount(() => {
    void checkForUpdate();
  });

  async function checkForUpdate() {
    if (!isTauri()) return;

    try {
      const update = await check();
      if (!update) return;

      pending = update;
      version = update.version;
      visible = true;

      let received = 0;
      await update.download((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          received += event.data.chunkLength;
          percent =
            total > 0 ? Math.min(100, Math.round((received / total) * 100)) : 0;
        } else if (event.event === "Finished") {
          percent = 100;
        }
      });
      phase = "ready";
    } catch (error) {
      // Нет сети или битый latest.json — молчим: обновление не должно мешать
      // работе с журналом, вручную его всегда можно поставить из релиза.
      if (import.meta.env.DEV) console.warn("update check failed", error);
      visible = false;
    }
  }

  async function installUpdate() {
    // Повторный клик не должен запускать вторую копию базы и установку.
    if (!pending || installing) return;

    installing = true;
    phase = "installing";
    try {
      const backupPath = await backupDatabase();
      onToast(t("update.backupReady", { path: backupPath }), "success");
      await pending.install();
      await relaunch();
    } catch (error) {
      // Без копии базы обновление не ставим: данные важнее новой версии.
      installing = false;
      phase = "ready";
      onToast(t("update.failed", { error: String(error) }), "error");
    }
  }
</script>

{#if visible}
  <section class="update-card" aria-label={t("update.title")}>
    <p class="update-text" aria-live="polite">
      {#if phase === "downloading"}
        {t("update.downloading", { version })}
      {:else if phase === "installing"}
        {t("update.installing", { version })}
      {:else}
        {t("update.ready", { version })}
      {/if}
    </p>

    {#if phase === "downloading"}
      <div
        class="update-track"
        class:indeterminate={total === 0}
        role="progressbar"
        aria-valuemin="0"
        aria-valuemax="100"
        aria-valuenow={total > 0 ? percent : undefined}
      >
        <div class="update-fill" style={`width: ${percent}%`}></div>
      </div>
    {:else if phase === "ready"}
      <div class="update-actions">
        <button
          type="button"
          class="btn btn-primary btn-sm"
          onclick={() => void installUpdate()}
        >
          {t("update.install")}
        </button>
        <button
          type="button"
          class="btn btn-secondary btn-sm"
          onclick={() => (visible = false)}
        >
          {t("update.later")}
        </button>
      </div>
    {/if}
  </section>
{/if}

<style>
  .update-card {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 90;
    width: min(360px, calc(100vw - 48px));
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
    background: var(--white);
    color: var(--ink);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.16);
  }

  .update-text {
    font-size: 14px;
    line-height: 1.4;
    letter-spacing: -0.01em;
    font-variant-numeric: tabular-nums;
  }

  .update-track {
    height: 4px;
    margin-top: 12px;
    border-radius: var(--radius-pill);
    background: var(--surface-muted);
    overflow: hidden;
  }

  .update-fill {
    height: 100%;
    background: var(--action-blue);
    transition: width 160ms ease;
  }

  /* Размер неизвестен — показываем движение, а не застывшие 0%. */
  .update-track.indeterminate .update-fill {
    width: 40% !important;
    animation: update-slide 1.2s ease-in-out infinite;
  }

  @keyframes update-slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(250%);
    }
  }

  .update-actions {
    display: flex;
    gap: 8px;
    margin-top: 14px;
  }
</style>
