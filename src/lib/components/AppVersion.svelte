<script lang="ts">
  import { APP_VERSION } from "../version";
</script>

<span class="app-version">v{APP_VERSION}</span>

<style>
  .app-version {
    font-size: 12px;
    font-weight: 500;
    letter-spacing: 0.01em;
    line-height: 1;
    /* Требование app-shell-ui: приглушённый серый запрещён для смыслового текста. */
    color: var(--text-muted-dark);
    font-variant-numeric: tabular-nums;
    user-select: none;
  }
</style>
