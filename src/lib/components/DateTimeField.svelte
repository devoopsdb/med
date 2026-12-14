<script lang="ts">
  import DatePicker from "./DatePicker.svelte";
  import TimeField from "./TimeField.svelte";
  import { nowTimeHm, todayIso } from "../dates";
  import { t } from "../i18n/index.svelte";

  interface Props {
    date: string;
    time: string;
    onDate: (value: string) => void;
    onTime: (value: string) => void;
    invalid?: boolean;
    dateInputId?: string;
    timeInputId?: string;
  }

  let {
    date,
    time,
    onDate,
    onTime,
    invalid = false,
    dateInputId,
    timeInputId,
  }: Props = $props();

  function setNow() {
    onDate(todayIso());
    onTime(nowTimeHm());
  }
</script>

<div class="date-time-row">
  <DatePicker
    id={dateInputId}
    value={date}
    {invalid}
    ariaLabel={t("form.dateAria")}
    onSelect={onDate}
  />
  <TimeField
    id={timeInputId}
    value={time}
    {invalid}
    ariaLabel={t("form.timeAria")}
    onSelect={onTime}
  />
  <button type="button" class="btn btn-secondary" onclick={setNow}>{t("form.now")}</button>
</div>

<style>
  .date-time-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }
</style>

