<script lang="ts">
  // A table of label and value. The values are written in the font of the window:
  // monospace is only for commands and logs.
  export let rows: [string, string][] = [];
</script>

<dl class="grid grid-cols-[minmax(190px,max-content)_1fr] gap-x-6 gap-y-2 rounded border border-border bg-surface px-5 py-4 text-[0.85rem]">
  {#each rows as [label, value]}
    <dt class="text-text-muted">{label}</dt>
    <dd class="text-text-bright break-all">{value}</dd>
  {/each}
</dl>
