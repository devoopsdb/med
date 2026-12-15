<script lang="ts">
  // oxlint-disable no-unused-vars -- identifiers are used from Svelte markup
  import { untrack } from "svelte";
  import {
    getReportData,
    type ReportDateRange,
    type ReportPayload,
    type TemperatureBucket,
  } from "../api";
  import { formatDisplayDate, parseDisplayDate, toLocalDateIso } from "../dates";
  import DatePicker from "../components/DatePicker.svelte";
  import ReportChartCard from "../components/ReportChartCard.svelte";
  import ReportDetailsModal from "../components/ReportDetailsModal.svelte";
  import { formatNumber, getLocale, t } from "../i18n/index.svelte";
  import { azCompare, gradeCompare } from "../sort";

  interface Props {
    visible: boolean;
    onExportRange: (range: ReportDateRange | null) => void;
  }

  let { visible, onExportRange }: Props = $props();

  type RangeKind = "all_time" | "today" | "last_7_days" | "last_30_days" | "custom";
  type PersonEntity = "students" | "grades";
  type PersonMetric = "quantity" | "visits";
  type ReasonMode = "diagnoses" | "first_aid";
  type ActivityMode = "weekday" | "hour";
  type DynamicsMetric = "quantity" | "visits" | "sent_home";

  interface DetailsColumn {
    key: string;
    label: string;
    numeric?: boolean;
  }

  interface DetailsData {
    title: string;
    columns: DetailsColumn[];
    rows: Array<Record<string, string | number>>;
  }

  const TOP_LIMIT = 10;

  const periods = $derived<Array<{ kind: RangeKind; label: string }>>([
    { kind: "all_time", label: t("reports.periodAllTime") },
    { kind: "today", label: t("reports.periodToday") },
    { kind: "last_7_days", label: t("reports.period7") },
    { kind: "last_30_days", label: t("reports.period30") },
    { kind: "custom", label: t("reports.periodCustom") },
  ]);

  /** Нормативные прозрачности корзин температуры: меняются только вместе со спекой. */
  const TEMPERATURE_ALPHA: Record<string, number> = {
    none: 0.25,
    low: 0.25,
    normal: 0.25,
    subfebrile: 0.55,
    fever: 1,
    high: 1,
  };

  /** Неизвестный ключ корзины показывается полной непрозрачностью, а не исчезает. */
  function temperatureColor(key: string): string {
    return `rgba(0, 102, 204, ${TEMPERATURE_ALPHA[key] ?? 1})`;
  }

  function daysAgo(days: number): string {
    const date = new Date();
    date.setDate(date.getDate() - days);
    return toLocalDateIso(date);
  }

  /** Существующая календарная дата в `YYYY-MM-DD`: `2026-02-31` не проходит. */
  function isRealIsoDate(value: string): boolean {
    return parseDisplayDate(formatDisplayDate(value)) !== null;
  }

  let kind = $state<RangeKind>("last_30_days");
  let customFrom = $state(daysAgo(29));
  let customTo = $state(daysAgo(0));
  let rangeError = $state("");
  let report = $state<ReportPayload | null>(null);
  /** Диапазон последнего успешного ответа: по нему подписан баннер и выгрузка. */
  let lastLoadedRange = $state<ReportDateRange | null>(null);
  let loading = $state(false);
  /** Обновить не удалось: то, что на экране, может быть от прошлого периода. */
  let loadError = $state(false);
  let personEntity = $state<PersonEntity>("students");
  let personMetric = $state<PersonMetric>("quantity");
  let reason = $state<ReasonMode>("diagnoses");
  let activityMode = $state<ActivityMode>("weekday");
  let dynamicsMetric = $state<DynamicsMetric>("quantity");
  let details = $state<"medications" | "persons" | "reasons" | null>(null);
  /** Кнопка, открывшая окно: на неё возвращается фокус после закрытия. */
  let detailsTrigger = $state<HTMLElement | null>(null);
  let customTimer: ReturnType<typeof setTimeout> | undefined;

  const isEmpty = $derived((report?.kpi.visit_count ?? 0) === 0);

  /** Первая загрузка провалилась: показывать нечего, и «нет записей» было бы неправдой. */
  const noDataAtAll = $derived(loadError && report === null);

  /**
   * Диапазон введён с ошибкой, но на экране остался отчёт прошлого периода.
   * Пометка важнее сообщения об ошибке загрузки: «Повторить» с некорректными
   * датами ничего не сделает.
   */
  const showingOtherPeriod = $derived(rangeError !== "" && report !== null);

  const sentHomeShare = $derived.by(() => {
    const kpi = report?.kpi;
    if (!kpi || kpi.visit_count === 0) {
      return 0;
    }
    return Math.round((kpi.sent_home_count / kpi.visit_count) * 100);
  });

  const medicationRows = $derived(report?.medications ?? []);
  const temperatureRows = $derived<TemperatureBucket[]>(report?.temperature ?? []);

  /** Имена и классы сравниваются тем же правилом, что и на бэкенде. */
  const nameCompare = (a: string, b: string): number =>
    personEntity === "students" ? azCompare(a, b) : gradeCompare(a, b);

  const personRows = $derived.by(() => {
    const payload = report;
    if (!payload) {
      return [];
    }
    const rows =
      personEntity === "students"
        ? payload.students.map((row) => ({
            name: row.full_name,
            quantity: row.total_quantity,
            visits: row.visit_count,
          }))
        : payload.grades.map((row) => ({
            name: row.name,
            quantity: row.total_quantity,
            visits: row.visit_count,
          }));

    const useQuantity = personMetric === "quantity";
    return [...rows].sort((a, b) => {
      const primary = useQuantity ? b.quantity - a.quantity : b.visits - a.visits;
      if (primary !== 0) {
        return primary;
      }
      const secondary = useQuantity ? b.visits - a.visits : b.quantity - a.quantity;
      if (secondary !== 0) {
        return secondary;
      }
      return nameCompare(a.name, b.name);
    });
  });

  const reasonRows = $derived.by(() => {
    const payload = report;
    if (!payload) {
      return [];
    }
    return reason === "diagnoses"
      ? payload.diagnoses.map((row) => ({
          name: row.name,
          visits: row.visit_count,
          quantity: row.total_quantity,
        }))
      : payload.first_aid.map((row) => ({
          name: row.name,
          visits: row.visit_count,
          quantity: 0,
        }));
  });

  /**
   * Приоритет сообщений: провал загрузки > пустой период > пустой срез.
   * Пустота среза достижима только для лекарств, первой помощи и температуры:
   * обращаемость и диагнозы при любом визите непусты, поэтому своих флагов не имеют.
   */
  /**
   * Приоритет сообщений: загрузка > провал загрузки > пустой период > пустой срез.
   * Пока первого ответа нет, «нет данных» было бы утверждением о периоде, который
   * ещё никто не проверял.
   */
  function emptyMessage(sliceMessage: string): string {
    if (loading && report === null) {
      return t("reports.loadingNote");
    }
    if (noDataAtAll) {
      return t("reports.staleNone");
    }
    if (isEmpty) {
      return t("reports.emptyNote");
    }
    return sliceMessage;
  }

  const medsEmpty = $derived(emptyMessage(medicationRows.length === 0 ? t("reports.emptyMedications") : ""));
  const personsEmpty = $derived(emptyMessage(""));
  const reasonsEmpty = $derived(
    emptyMessage(reason === "first_aid" && reasonRows.length === 0 ? t("reports.emptyFirstAid") : ""),
  );

  const temperatureMeasured = $derived(
    temperatureRows.reduce((sum, row) => (row.key === "none" ? sum : sum + row.visit_count), 0),
  );
  const temperatureNone = $derived(temperatureRows.find((row) => row.key === "none")?.visit_count ?? 0);
  const temperatureEmpty = $derived(
    emptyMessage(temperatureMeasured === 0 ? t("reports.emptyTemperature", { count: temperatureNone }) : ""),
  );

  const dynamicsValues = $derived(
    (report?.dynamics ?? []).map((point) =>
      dynamicsMetric === "quantity"
        ? point.total_quantity
        : dynamicsMetric === "visits"
          ? point.visit_count
          : point.sent_home_count,
    ),
  );
  const dynamicsEmpty = $derived(
    emptyMessage(
      dynamicsValues.length === 0 || dynamicsValues.every((value) => value === 0) ? t("reports.emptyMetric") : "",
    ),
  );

  const activityRows = $derived(
    activityMode === "weekday"
      ? (report?.weekday_activity ?? []).map((point) => ({ label: point.day_label, value: point.total_quantity }))
      : (report?.hour_activity ?? []).map((point) => ({ label: point.hour_label, value: point.total_quantity })),
  );
  const activityEmpty = $derived(
    emptyMessage(
      activityRows.length === 0 || activityRows.every((row) => row.value === 0) ? t("reports.emptyMetric") : "",
    ),
  );

  /** Доступное имя: тема остаётся префиксом, числа дописываются сводкой. */
  function chartLabel(theme: string, rows: Array<{ name: string; value: number }>): string {
    if (rows.length === 0) {
      return theme;
    }
    let leader = rows[0];
    for (const row of rows) {
      if (row.value > leader.value) {
        leader = row;
      }
    }
    return `${theme}. ${t("reports.chartSummary", {
      count: rows.length,
      name: leader.name,
      value: formatNumber(leader.value),
    })}`;
  }

  const medsLabel = $derived(
    chartLabel(
      t("reports.chartMedsAria"),
      medicationRows.map((row) => ({ name: row.name, value: row.total_quantity })),
    ),
  );
  const personsLabel = $derived(
    chartLabel(
      t("reports.chartPersonsAria"),
      personRows.map((row) => ({ name: row.name, value: personMetric === "quantity" ? row.quantity : row.visits })),
    ),
  );
  const reasonsLabel = $derived(
    chartLabel(
      t("reports.chartReasonsAria"),
      reasonRows.map((row) => ({ name: row.name, value: row.visits })),
    ),
  );
  const temperatureLabel = $derived(
    chartLabel(
      t("reports.chartTemperatureAria"),
      temperatureRows.map((row) => ({ name: row.label, value: row.visit_count })),
    ),
  );
  const dynamicsLabel = $derived(
    chartLabel(
      t("reports.chartDynamicsAria"),
      (report?.dynamics ?? []).map((point, index) => ({ name: point.label, value: dynamicsValues[index] ?? 0 })),
    ),
  );
  const activityLabel = $derived(
    chartLabel(
      t("reports.chartActivityAria"),
      activityRows.map((row) => ({ name: row.label, value: row.value })),
    ),
  );

  const detailsData = $derived.by<DetailsData | null>(() => {
    if (!details) {
      return null;
    }
    if (details === "medications") {
      return {
        title: t("reports.topMedications"),
        columns: [
          { key: "name", label: t("reports.colMedication") },
          { key: "quantity", label: t("reports.colQuantity"), numeric: true },
          { key: "visits", label: t("reports.colVisits"), numeric: true },
        ],
        rows: medicationRows.map((row) => ({
          name: row.name,
          quantity: row.total_quantity,
          visits: row.visit_count,
        })),
      };
    }
    if (details === "persons") {
      return {
        title: personEntity === "students" ? `${t("reports.persons")}: ${t("reports.entityStudents").toLowerCase()}` : `${t("reports.persons")}: ${t("reports.entityClasses").toLowerCase()}`,
        columns: [
          { key: "name", label: personEntity === "students" ? t("reports.colFullName") : t("reports.colGrade") },
          { key: "visits", label: t("reports.colVisits"), numeric: true },
          { key: "quantity", label: t("reports.colQuantity"), numeric: true },
        ],
        rows: personRows.map((row) => ({
          name: row.name,
          visits: row.visits,
          quantity: row.quantity,
        })),
      };
    }
    if (reason === "diagnoses") {
      return {
        title: `${t("reports.reasons")}: ${t("reports.reasonDiagnoses").toLowerCase()}`,
        columns: [
          { key: "name", label: t("reports.colDiagnosis") },
          { key: "visits", label: t("reports.colVisits"), numeric: true },
          { key: "quantity", label: t("reports.colQuantity"), numeric: true },
        ],
        rows: reasonRows.map((row) => ({
          name: row.name,
          visits: row.visits,
          quantity: row.quantity,
        })),
      };
    }
    return {
      title: `${t("reports.reasons")}: ${t("reports.reasonFirstAid").toLowerCase()}`,
      columns: [
        { key: "name", label: t("reports.colAction") },
        { key: "visits", label: t("reports.colVisits"), numeric: true },
      ],
      rows: reasonRows.map((row) => ({ name: row.name, visits: row.visits })),
    };
  });

  $effect(() => {
    // Таймер дебаунса не должен доживать до размонтирования.
    return () => {
      if (customTimer) {
        clearTimeout(customTimer);
      }
    };
  });

  $effect(() => {
    if (!visible) {
      return;
    }
    // Подписи срезов — корзины температуры, отсутствующий диагноз, дни —
    // приходят с бэкенда готовыми строками: без перезапроса после смены
    // языка они остаются на прежнем.
    getLocale();
    untrack(() => void reload());
  });

  function resolveRange(): ReportDateRange | null {
    rangeError = "";
    if (kind !== "custom") {
      return { kind };
    }
    if (!customFrom.trim() || !customTo.trim()) {
      rangeError = t("reports.errBothDates");
      return null;
    }
    const from = isRealIsoDate(customFrom) ? customFrom : null;
    const to = isRealIsoDate(customTo) ? customTo : null;
    if (!from || !to) {
      rangeError = t("reports.errInvalidDates");
      return null;
    }
    if (from > to) {
      rangeError = t("reports.errOrder");
      return null;
    }
    return { kind: "custom", from_date: from, to_date: to };
  }

  async function reload() {
    const range = resolveRange();
    if (!range) {
      return;
    }

    loading = true;
    try {
      report = await getReportData(range);
      loadError = false;
      // Выгрузка следует за экраном: диапазон объявляется только после успеха.
      lastLoadedRange = range;
      onExportRange(range);
    } catch {
      // Об ошибке сообщает баннер: тост исчезал раньше, чем его успевали прочесть.
      loadError = true;
    } finally {
      loading = false;
    }
  }

  function openDetails(target: EventTarget | null, which: "medications" | "persons" | "reasons") {
    detailsTrigger = target instanceof HTMLElement ? target : null;
    details = which;
  }

  function closeDetails() {
    details = null;
    detailsTrigger?.focus();
  }

  function selectKind(next: RangeKind) {
    if (kind === next) {
      return;
    }
    kind = next;
    void reload();
  }

  function scheduleCustomReload() {
    if (customTimer) {
      clearTimeout(customTimer);
    }
    customTimer = setTimeout(() => void reload(), 400);
  }

  /** Название любого диапазона: одно и то же для шапки модалки и баннера. */
  function rangeLabel(range: ReportDateRange | null): string {
    if (!range) {
      return "";
    }
    if (range.kind === "custom") {
      return t("reports.periodRange", {
        from: range.from_date ? formatDisplayDate(range.from_date) : "—",
        to: range.to_date ? formatDisplayDate(range.to_date) : "—",
      });
    }
    const label = periods.find((period) => period.kind === range.kind)?.label ?? "";
    return label.toLowerCase();
  }

  /** Диапазон, выбранный в интерфейсе прямо сейчас — даже если он некорректен. */
  function selectedRange(): ReportDateRange {
    return kind === "custom" ? { kind: "custom", from_date: customFrom, to_date: customTo } : { kind };
  }

  function periodLabel(): string {
    return t("reports.periodLabel", { range: rangeLabel(selectedRange()) });
  }

  const medsTop = $derived(medicationRows.slice(0, TOP_LIMIT));
  const personsTop = $derived(personRows.slice(0, TOP_LIMIT));
  const reasonsTop = $derived(reasonRows.slice(0, TOP_LIMIT));

  // Форма каждой диаграммы описывается здесь, а холст и его жизненный цикл
  // держит `ReportChartCard`: шесть копий опций Chart.js больше не нужны.
  const medsChart = $derived(
    medsTop.length === 0
      ? null
      : {
          type: "bar" as const,
          horizontal: true,
          labels: medsTop.map((row) => row.name),
          values: medsTop.map((row) => row.total_quantity),
        },
  );

  const personsChart = $derived(
    personsTop.length === 0
      ? null
      : {
          type: "bar" as const,
          horizontal: true,
          labels: personsTop.map((row) => row.name),
          values: personsTop.map((row) => (personMetric === "quantity" ? row.quantity : row.visits)),
        },
  );

  const reasonsChart = $derived(
    reasonsTop.length === 0
      ? null
      : {
          type: "bar" as const,
          horizontal: true,
          labels: reasonsTop.map((row) => row.name),
          values: reasonsTop.map((row) => row.visits),
        },
  );

  const temperatureChart = $derived(
    temperatureRows.length === 0
      ? null
      : {
          type: "bar" as const,
          labels: temperatureRows.map((row) => row.label),
          values: temperatureRows.map((row) => row.visit_count),
          colors: temperatureRows.map((row) => temperatureColor(row.key)),
          barThickness: 26,
          borderRadius: 4,
          tickSize: 12,
        },
  );

  const dynamicsChart = $derived(
    (report?.dynamics ?? []).length === 0
      ? null
      : {
          type: "line" as const,
          labels: (report?.dynamics ?? []).map((point) => point.label),
          values: dynamicsValues,
          tickSize: 12,
        },
  );

  const activityChart = $derived(
    activityRows.length === 0
      ? null
      : {
          type: "bar" as const,
          labels: activityRows.map((row) => row.label),
          values: activityRows.map((row) => row.value),
          barThickness: activityMode === "weekday" ? 22 : 10,
          borderRadius: 4,
        },
  );
</script>

<div class="page">
  <section class="periods" aria-labelledby="period-title">
    <h2 id="period-title">{t("reports.periodTitle")}</h2>
    <div class="period-row" role="group" aria-label={t("reports.periodAria")}>
      {#each periods as period (period.kind)}
        <button
          type="button"
          class="pill"
          class:active={kind === period.kind}
          aria-pressed={kind === period.kind}
          onclick={() => selectKind(period.kind)}
        >
          {period.label}
        </button>
      {/each}
    </div>

    {#if kind === "custom"}
      <div class="custom-range">
        <div class="field custom-field">
          <label class="field-label" for="report-from">{t("reports.from")}</label>
          <DatePicker
            id="report-from"
            value={customFrom}
            invalid={Boolean(rangeError)}
            ariaLabel={t("reports.from")}
            onSelect={(iso) => {
              customFrom = iso;
              scheduleCustomReload();
            }}
          />
        </div>
        <div class="field custom-field">
          <label class="field-label" for="report-to">{t("reports.to")}</label>
          <DatePicker
            id="report-to"
            value={customTo}
            invalid={Boolean(rangeError)}
            ariaLabel={t("reports.to")}
            onSelect={(iso) => {
              customTo = iso;
              scheduleCustomReload();
            }}
          />
        </div>
        {#if rangeError}<span class="field-error custom-error">{rangeError}</span>{/if}
      </div>
    {/if}
  </section>

  {#if showingOtherPeriod}
    <div class="stale-banner" role="status">
      <span>{t("reports.staleOtherPeriod", { range: rangeLabel(lastLoadedRange) })}</span>
    </div>
  {:else if loadError}
    <div class="stale-banner" role="status">
      <span>{noDataAtAll ? t("reports.staleNone") : t("reports.staleData")}</span>
      <button type="button" class="btn btn-sm btn-secondary" onclick={() => void reload()}>
        {t("reports.retry")}
      </button>
    </div>
  {/if}

  <section class="section-dark kpi-section" aria-labelledby="kpi-title">
    <div class="kpi-head">
      <h2 id="kpi-title">{t("reports.kpiTitle")}</h2>
      {#if loading}<span class="kpi-loading">{t("reports.kpiLoading")}</span>{/if}
    </div>
    <div class="kpi-grid">
      <article class="kpi-card">
        <span class="kpi-label">{t("reports.kpiUnits")}</span>
        <strong class="kpi-value">{formatNumber(report?.kpi.total_quantity ?? 0)}</strong>
      </article>
      <article class="kpi-card">
        <span class="kpi-label">{t("reports.kpiVisits")}</span>
        <strong class="kpi-value">{formatNumber(report?.kpi.visit_count ?? 0)}</strong>
      </article>
      <article class="kpi-card">
        <span class="kpi-label">{t("reports.kpiStudents")}</span>
        <strong class="kpi-value">{formatNumber(report?.kpi.unique_students ?? 0)}</strong>
      </article>
      <article class="kpi-card">
        <span class="kpi-label">{t("reports.kpiMedicationNames")}</span>
        <strong class="kpi-value">{formatNumber(report?.kpi.unique_medications ?? 0)}</strong>
      </article>
      <article class="kpi-card">
        <span class="kpi-label">{t("reports.kpiSentHome")}</span>
        <strong class="kpi-value">{formatNumber(report?.kpi.sent_home_count ?? 0)}</strong>
        {#if (report?.kpi.visit_count ?? 0) > 0}
          <span class="kpi-sub">{t("reports.kpiSentHomeShare", { share: sentHomeShare })}</span>
        {/if}
      </article>
      <article class="kpi-card">
        <span class="kpi-label">{t("reports.kpiFever")}</span>
        <strong class="kpi-value">{formatNumber(report?.kpi.fever_count ?? 0)}</strong>
      </article>
    </div>
  </section>

  <div class="charts">
    <ReportChartCard
      titleId="top-meds-title"
      title={t("reports.topMedications")}
      ariaLabel={medsLabel}
      emptyNote={medsEmpty}
      visible={visible}
      config={medsChart}
    >
      {#snippet controls()}
        <span class="chart-note">{t("reports.chartNotePcs")}</span>
        {#if medicationRows.length > 0}
          <button
            type="button"
            class="more-btn"
            onclick={(event) => openDetails(event.currentTarget, "medications")}
            aria-label={t("reports.showAllAria", { count: medicationRows.length })}
          >
            {t("reports.showAll", { count: medicationRows.length })}
          </button>
        {/if}
      {/snippet}
    </ReportChartCard>

    <ReportChartCard
      titleId="persons-title"
      title={t("reports.persons")}
      ariaLabel={personsLabel}
      emptyNote={personsEmpty}
      visible={visible}
      config={personsChart}
    >
      {#snippet controls()}
        <div class="toggle" role="group" aria-label={t("reports.toggleEntity")}>
          <button
            type="button"
            class="toggle-btn"
            class:active={personEntity === "students"}
            aria-pressed={personEntity === "students"}
            onclick={() => (personEntity = "students")}
          >
            {t("reports.entityStudents")}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:active={personEntity === "grades"}
            aria-pressed={personEntity === "grades"}
            onclick={() => (personEntity = "grades")}
          >
            {t("reports.entityClasses")}
          </button>
        </div>
        <div class="toggle" role="group" aria-label={t("reports.toggleMetric")}>
          <button
            type="button"
            class="toggle-btn"
            class:active={personMetric === "quantity"}
            aria-pressed={personMetric === "quantity"}
            onclick={() => (personMetric = "quantity")}
          >
            {t("reports.metricPcs")}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:active={personMetric === "visits"}
            aria-pressed={personMetric === "visits"}
            onclick={() => (personMetric = "visits")}
          >
            {t("reports.metricVisits")}
          </button>
        </div>
        {#if personRows.length > 0}
          <button
            type="button"
            class="more-btn"
            onclick={(event) => openDetails(event.currentTarget, "persons")}
            aria-label={t("reports.showAllAria", { count: personRows.length })}
          >
            {t("reports.showAll", { count: personRows.length })}
          </button>
        {/if}
      {/snippet}
    </ReportChartCard>

    <ReportChartCard
      titleId="reasons-title"
      title={t("reports.reasons")}
      ariaLabel={reasonsLabel}
      emptyNote={reasonsEmpty}
      visible={visible}
      config={reasonsChart}
    >
      {#snippet controls()}
        <div class="toggle" role="group" aria-label={t("reports.toggleReason")}>
          <button
            type="button"
            class="toggle-btn"
            class:active={reason === "diagnoses"}
            aria-pressed={reason === "diagnoses"}
            onclick={() => (reason = "diagnoses")}
          >
            {t("reports.reasonDiagnoses")}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:active={reason === "first_aid"}
            aria-pressed={reason === "first_aid"}
            onclick={() => (reason = "first_aid")}
          >
            {t("reports.reasonFirstAid")}
          </button>
        </div>
        {#if reasonRows.length > 0}
          <button
            type="button"
            class="more-btn"
            onclick={(event) => openDetails(event.currentTarget, "reasons")}
            aria-label={t("reports.showAllAria", { count: reasonRows.length })}
          >
            {t("reports.showAll", { count: reasonRows.length })}
          </button>
        {/if}
      {/snippet}
    </ReportChartCard>

    <ReportChartCard
      titleId="temperature-title"
      title={t("reports.temperature")}
      ariaLabel={temperatureLabel}
      emptyNote={temperatureEmpty}
      visible={visible}
      config={temperatureChart}
    >
      {#snippet controls()}
        <span class="chart-note">{t("reports.chartNoteBuckets")}</span>
      {/snippet}
    </ReportChartCard>

    <ReportChartCard
      titleId="dynamics-title"
      title={t("reports.dynamics")}
      ariaLabel={dynamicsLabel}
      emptyNote={dynamicsEmpty}
      visible={visible}
      config={dynamicsChart}
    >
      {#snippet controls()}
        <div class="toggle" role="group" aria-label={t("reports.toggleDynamics")}>
          <button
            type="button"
            class="toggle-btn"
            class:active={dynamicsMetric === "quantity"}
            aria-pressed={dynamicsMetric === "quantity"}
            onclick={() => (dynamicsMetric = "quantity")}
          >
            {t("reports.metricPcs")}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:active={dynamicsMetric === "visits"}
            aria-pressed={dynamicsMetric === "visits"}
            onclick={() => (dynamicsMetric = "visits")}
          >
            {t("reports.metricVisits")}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:active={dynamicsMetric === "sent_home"}
            aria-pressed={dynamicsMetric === "sent_home"}
            onclick={() => (dynamicsMetric = "sent_home")}
          >
            {t("reports.metricHome")}
          </button>
        </div>
        <span class="chart-note">
          {report?.dynamics_granularity === "month" ? t("reports.byMonth") : t("reports.byDay")}
        </span>
      {/snippet}
    </ReportChartCard>

    <ReportChartCard
      titleId="activity-title"
      title={t("reports.activity")}
      ariaLabel={activityLabel}
      emptyNote={activityEmpty}
      visible={visible}
      config={activityChart}
    >
      {#snippet controls()}
        <div class="toggle" role="group" aria-label={t("reports.toggleActivity")}>
          <button
            type="button"
            class="toggle-btn"
            class:active={activityMode === "weekday"}
            aria-pressed={activityMode === "weekday"}
            onclick={() => (activityMode = "weekday")}
          >
            {t("reports.activityWeekdays")}
          </button>
          <button
            type="button"
            class="toggle-btn"
            class:active={activityMode === "hour"}
            aria-pressed={activityMode === "hour"}
            onclick={() => (activityMode = "hour")}
          >
            {t("reports.activityHours")}
          </button>
        </div>
      {/snippet}
    </ReportChartCard>
  </div>
</div>
{#if detailsData}
  <ReportDetailsModal
    title={detailsData.title}
    subtitle={periodLabel()}
    columns={detailsData.columns}
    rows={detailsData.rows}
    onClose={closeDetails}
  />
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 27px;
  }

  .periods {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .period-row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .pill {
    padding: 7px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--white);
    font-size: 14px;
    color: var(--ink);
    transition:
      transform 120ms ease,
      background-color 120ms ease,
      color 120ms ease;
  }

  .pill:active {
    transform: scale(0.95);
  }

  .pill:hover {
    background: var(--surface-muted);
  }

  .pill.active {
    background: var(--white);
    border: 2px solid var(--focus-blue);
    padding: 6px 15px;
    color: var(--ink);
  }

  .custom-range {
    display: flex;
    align-items: flex-end;
    gap: 14px;
    flex-wrap: wrap;
  }

  .custom-field {
    width: 200px;
  }

  .custom-error {
    padding-bottom: 11px;
  }

  /* Скругление — свойство карточки, а не широкой тёмной полосы, поэтому
     задаётся здесь, а не в глобальном .section-dark. */
  .kpi-section {
    padding: 24px 26px 26px;
    border-radius: var(--radius-card);
  }

  .kpi-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 18px;
  }

  .kpi-head h2 {
    color: var(--white);
    font-size: 20px;
  }

  .kpi-loading {
    color: var(--text-muted-dark);
    font-size: 14px;
  }

  .stale-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    padding: 12px 18px;
    font-size: 14px;
    color: var(--ink);
    background: var(--surface-muted);
    border: 1px solid var(--border);
    border-radius: var(--radius-card);
  }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 14px;
  }

  .kpi-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 18px;
    background: var(--surface-tile-2);
    border: 1px solid var(--border-dark);
    border-radius: var(--radius-card);
  }

  .kpi-label {
    font-size: 14px;
    color: var(--text-muted-dark);
    letter-spacing: -0.01em;
  }

  .kpi-value {
    font-size: 34px;
    font-weight: 600;
    letter-spacing: -0.03em;
    color: var(--white);
    line-height: 1.05;
    font-variant-numeric: tabular-nums;
  }

  .kpi-sub {
    font-size: 12px;
    color: var(--text-muted-dark);
  }

  .charts {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 18px;
  }

  .chart-note {
    font-size: 12px;
    color: var(--ink-secondary);
  }

  .toggle {
    display: inline-flex;
    padding: 2px;
    background: var(--surface-muted);
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
  }

  .toggle-btn {
    padding: 3px 11px;
    border-radius: var(--radius-pill);
    font-size: 12px;
    color: var(--ink-secondary);
    transition:
      background-color 120ms ease,
      color 120ms ease;
  }

  .toggle-btn.active {
    background: var(--white);
    color: var(--ink);
  }

  .more-btn {
    padding: 3px 11px;
    border: 1px solid var(--border);
    border-radius: var(--radius-pill);
    background: var(--white);
    font-size: 12px;
    color: var(--ink);
    transition: background-color 120ms ease;
  }

  .more-btn:hover {
    background: var(--surface-muted);
  }

  @media (max-width: 1400px) {
    .kpi-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .charts {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 820px) {
    .kpi-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .charts {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
