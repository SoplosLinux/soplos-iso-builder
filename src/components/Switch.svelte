<script lang="ts">
  // An option that is on or off, with what it does said in one sentence under it.
  export let checked = false;
  export let label: string;
  export let help = "";
</script>

<label class="flex items-start gap-3 cursor-pointer select-none">
  <span class="relative shrink-0 mt-0.5">
    <input type="checkbox" class="peer sr-only" bind:checked />
    <span class="block w-9 h-5 rounded-full bg-surface-2 border border-border transition-colors peer-checked:bg-primary peer-checked:border-primary peer-focus-visible:ring-2 peer-focus-visible:ring-primary/60"></span>
    <span class="absolute top-[3px] left-[3px] w-3.5 h-3.5 rounded-full bg-text-muted transition-transform peer-checked:translate-x-4 peer-checked:bg-white"></span>
  </span>
  <span class="flex flex-col gap-0.5 min-w-0">
    <span class="text-[0.85rem] text-text-bright">{label}</span>
    {#if help}<span class="text-[0.78rem] text-text-muted leading-relaxed">{help}</span>{/if}
  </span>
</label>
