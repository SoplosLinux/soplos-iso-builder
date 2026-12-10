<script lang="ts">
  import { ChevronDown } from "lucide-svelte";

  // A block that is closed until the user opens it: the technical details.
  export let title: string;
  let open = false;
</script>

<div class="rounded border border-border bg-surface">
  <button
    class="w-full flex items-center justify-between gap-2 px-4 py-2.5 text-left text-[0.82rem] text-text hover:text-text-bright"
    aria-expanded={open}
    on:click={() => (open = !open)}
  >
    <span>{title}</span>
    <ChevronDown size={16} class="shrink-0 transition-transform {open ? '' : '-rotate-90'}" />
  </button>
  {#if open}
    <div class="flex flex-col gap-4 px-4 pb-4 pt-1 border-t border-border">
      <slot />
    </div>
  {/if}
</div>
