<script lang="ts">
  import { _ } from "svelte-i18n";
  import { Copy, Check } from "lucide-svelte";

  // A command to run in a terminal, with a button that copies it. The text can also
  // be selected by hand, in case the clipboard of the system does not answer.
  export let lines: string[];

  let box: HTMLTextAreaElement;
  let copied = false;

  async function copy() {
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      box?.focus();
      box?.select();
    }
  }
</script>

<div class="flex items-start gap-2">
  <textarea
    bind:this={box}
    readonly
    rows={lines.length}
    class="flex-1 min-w-0 resize-none bg-dark border border-border rounded px-3 py-2 text-[0.78rem] text-text-bright font-mono leading-relaxed outline-none focus-visible:ring-2 focus-visible:ring-primary/60"
    value={lines.join("\n")}
  ></textarea>
  <button
    class="flex items-center gap-1.5 px-3 py-2 rounded border border-border text-text hover:bg-surface-2 text-[0.78rem] shrink-0"
    on:click={copy}
  >
    <svelte:component this={copied ? Check : Copy} size={14} class={copied ? "text-success" : ""} />
    {copied ? $_("home.fix.copied") : $_("home.fix.copy")}
  </button>
</div>
