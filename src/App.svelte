<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { save } from "@tauri-apps/plugin-dialog";
  import DispensingView from "./lib/views/DispensingView.svelte";
  import ReportsView from "./lib/views/ReportsView.svelte";
  import DictionariesView from "./lib/views/DictionariesView.svelte";
  import LanguageSwitcher from "./lib/components/LanguageSwitcher.svelte";
  import AppVersion from "./lib/components/AppVersion.svelte";
  import UpdaterBanner from "./lib/components/UpdaterBanner.svelte";
  import { exportToExcel, setLanguage, type ReportDateRange } from "./lib/api";
  import { toLocalDateIso } from "./lib/dates";
  import { t } from "./lib/i18n/index.svelte";

  type Tab = "dispensing" | "reports" | "dictionaries";
  type ToastKind = "success" | "error";

  const tabs = $derived<Array<{ id: Tab; label: string; title: string }>>([
    { id: "dispensing", label: t("nav.dispensing"), title: t("title.dispensing") },
    { id: "reports", label: t("nav.reports"), title: t("title.reports") },
    { id: "dictionaries", label: t("nav.dictionaries"), title: t("title.dictionaries") },
  ]);

  let activeTab = $state<Tab>("dispensing");
  let reportRange = $state<ReportDateRange | null>({ kind: "last_30_days" });
  let toastMessage = $state("");
  let toastKind = $state<ToastKind>("success");
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  const activeTitle = $derived(
    tabs.find((tab) => tab.id === activeTab)?.title ?? "",
  );

  function showToast(message: string, kind: ToastKind) {
    toastMessage = message;
    toastKind = kind;
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
    toastTimer = setTimeout(() => {
      toastMessage = "";
    }, 4200);
  }

  /**
   * Сначала сохраняем язык на бэкенде и только потом меняем локаль: страница
   * перезапрашивает отчёт сразу после смены и должна получить подписи уже на
   * новом языке. Сбой записи показывается, но не блокирует интерфейс.
   */
  async function persistLocale(locale: "az" | "ru" | "en") {
    try {
      await setLanguage(locale);
    } catch (error) {
      showToast(String(error), "error");
    }
  }

  function closeToast() {
    toastMessage = "";
    if (toastTimer) {
      clearTimeout(toastTimer);
    }
  }

  async function handleExport() {
    const range: ReportDateRange | null =
      activeTab === "reports" ? reportRange : { kind: "all_time" };

    if (!range) {
      showToast(t("export.invalidRange"), "error");
      return;
    }

    try {
      const selected = await save({
        defaultPath: `medlog_hesabat_${toLocalDateIso(new Date())}.xlsx`,
        filters: [{ name: "Excel", extensions: ["xlsx"] }],
      });
      if (!selected) return;

      const result = await exportToExcel(range, selected);
      showToast(t("export.saved", { path: result.file_path }), "success");
    } catch (error) {
      showToast(String(error), "error");
    }
  }
</script>

<div class="app">
  <nav class="global-nav" aria-label={t("nav.aria")}>
    <div class="global-inner">
      <span class="brand">
        <svg class="brand-mark" viewBox="22 22 212 212" aria-hidden="true" focusable="false">
          <path
            fill="currentColor"
            d="M216.43,39.6a53.27,53.27,0,0,0-75.33,0L39.6,141.09a53.26,53.26,0,0,0,75.32,75.31L216.43,114.91A53.32,53.32,0,0,0,216.43,39.6Zm-11.32,64-50.75,50.74-52.69-52.68,50.75-50.75a37.26,37.26,0,0,1,52.69,52.69ZM189.68,82.34a8,8,0,0,1,0,11.32l-24,24a8,8,0,1,1-11.31-11.32l24-24A8,8,0,0,1,189.68,82.34Z"
          />
        </svg>
        Med
      </span>
      <div class="nav-tabs">
        {#each tabs as tab (tab.id)}
          <button
            type="button"
            class="nav-tab"
            class:active={activeTab === tab.id}
            aria-current={activeTab === tab.id ? "page" : undefined}
            onclick={() => (activeTab = tab.id)}
          >
            {tab.label}
          </button>
        {/each}
      </div>
      <div class="nav-end">
        <AppVersion />
        <LanguageSwitcher onChange={(locale) => persistLocale(locale)} />
      </div>
    </div>
  </nav>

  <div class="sub-nav-frosted">
    <div class="sub-inner">
      {#if activeTitle}
        <h1>{activeTitle}</h1>
      {/if}
      <button type="button" class="btn btn-primary export-btn" onclick={() => void handleExport()}>
        {t("export.button")}
      </button>
    </div>
  </div>

  <main class="content">
    <div class="tab-panel" hidden={activeTab !== "dispensing"}>
      <DispensingView visible={activeTab === "dispensing"} onToast={showToast} />
    </div>
    <div class="tab-panel" hidden={activeTab !== "reports"}>
      <ReportsView
        visible={activeTab === "reports"}
        onExportRange={(range) => (reportRange = range)}
      />
    </div>
    <div class="tab-panel" hidden={activeTab !== "dictionaries"}>
      <DictionariesView visible={activeTab === "dictionaries"} onToast={showToast} />
    </div>
  </main>
</div>

<UpdaterBanner onToast={showToast} />

{#if toastMessage}
  <div class="toast" class:error={toastKind === "error"} role="status">
    <span>{toastMessage}</span>
    <button type="button" class="toast-close" aria-label={t("toast.close")} onclick={closeToast}>
      ×
    </button>
  </div>
{/if}

<style>
  .app {
    display: flex;
    flex-direction: column;
    min-height: 100vh;
  }

  .global-nav {
    position: sticky;
    top: 0;
    z-index: 30;
    height: 44px;
    background: var(--surface-black);
    color: var(--white);
  }

  .global-inner {
    display: flex;
    align-items: center;
    gap: 26px;
    width: min(1760px, 100%);
    height: 100%;
    margin: 0 auto;
    padding: 0 32px;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.01em;
    color: var(--white);
  }

  .brand-mark {
    width: 17px;
    height: 17px;
    flex: 0 0 auto;
  }

  /* Версия — пассивная метка слева от переключателя языка; `auto` держит группу у правого края. */
  .nav-end {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-left: auto;
  }

  .nav-tabs {
    display: flex;
    gap: 4px;
    height: 100%;
  }

  .nav-tab {
    height: 100%;
    padding: 0 14px;
    font-size: 14px;
    letter-spacing: -0.01em;
    color: #cccccc;
    transition: color 120ms ease;
  }

  .nav-tab:hover {
    color: var(--white);
  }

  .nav-tab.active {
    color: var(--white);
    box-shadow: inset 0 -2px 0 var(--link-dark);
  }

  .sub-nav-frosted {
    position: sticky;
    top: 44px;
    z-index: 25;
    height: 52px;
    background: var(--surface-muted);
    border-bottom: 1px solid rgba(0, 0, 0, 0.08);
  }

  .sub-inner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 24px;
    width: min(1760px, 100%);
    height: 100%;
    margin: 0 auto;
    padding: 0 32px;
  }

  .sub-inner h1 {
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }

  .export-btn {
    /* Заголовок вкладки может отсутствовать — кнопка всё равно справа. */
    margin-left: auto;
    min-height: 32px;
    font-size: 14px;
    padding: 0 16px;
  }

  .content {
    flex: 1;
    width: min(1760px, 100%);
    margin: 0 auto;
    padding: 26px 32px 48px;
  }

  .tab-panel[hidden] {
    display: none;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 28px;
    transform: translateX(-50%);
    z-index: 100;
    display: flex;
    align-items: center;
    gap: 14px;
    max-width: min(720px, calc(100vw - 48px));
    padding: 11px 14px 11px 20px;
    border-radius: var(--radius-pill);
    background: var(--ink);
    color: var(--white);
    font-size: 14px;
    letter-spacing: -0.01em;
  }

  .toast.error {
    background: var(--surface-tile-2);
    border: 1px solid var(--error-dark);
    color: var(--white);
  }

  .toast-close {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-pill);
    color: rgba(255, 255, 255, 0.72);
    font-size: 18px;
    line-height: 1;
  }

  .toast-close:hover {
    color: var(--white);
  }
</style>
