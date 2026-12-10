<script lang="ts">
  // A list of lines in a box that scrolls: rules, folders, files.
  export let title = "";
  export let lines: string[] = [];
  export let max = 220;
</script>

<div>
  {#if title}
    <h3 class="text-[0.72rem] font-semibold tracking-[0.08em] uppercase text-text-muted/70 mb-2">{title}</h3>
  {/if}
  <pre
    class="content-scroll overflow-auto rounded border border-border bg-dark p-3 text-[0.74rem] text-text font-mono leading-relaxed select-text"
    style="max-height: {max}px">{lines.join("\n")}</pre>
</div>
