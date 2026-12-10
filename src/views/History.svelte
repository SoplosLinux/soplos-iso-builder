<script lang="ts">
  import { _, locale } from "svelte-i18n";
  import { Disc, FolderOpen, RefreshCw } from "lucide-svelte";
  import { api } from "../lib/api";
  import { editions, selectedEdition } from "../lib/edition";
  import { formatBytes, formatDate } from "../lib/format";

  interface IsoFile {
    path: string;
    size: number;
    modified: number;
  }

  let isos: IsoFile[] = [];
  let loading = false;
  let failed = "";

  $: current = $editions.find((e) => e.codename === $selectedEdition);
  // The list is read again when another edition is chosen.
  $: if ($selectedEdition) void load($selectedEdition);

  async function load(codename: string) {
    loading = true;
    failed = "";
    try {
      isos = await api.invoke<IsoFile[]>("list_isos", { codename });
    } catch (error) {
      isos = [];
      failed = String(error);
    } finally {
      loading = false;
    }
  }

  async function openFolder() {
    failed = "";
    try {
      await api.invoke("open_iso_folder", { codename: $selectedEdition });
    } catch (error) {
      failed = String(error);
    }
  }
</script>

<div class="flex flex-col gap-4 max-w-[820px]">
  {#if isos.length}
    <ul class="flex flex-col rounded border border-border bg-surface divide-y divide-border">
      {#each isos as iso}
        <li class="flex items-center gap-3 px-5 py-3">
          <Disc size={20} class="shrink-0 text-primary" />
          <div class="min-w-0 flex-1">
            <p class="text-[0.88rem] text-text-bright font-mono break-all">{iso.path.split("/").pop()}</p>
            <p class="text-[0.78rem] text-text-muted">{formatBytes(iso.size)} · {formatDate(iso.modified, $locale ?? undefined)}</p>
          </div>
        </li>
      {/each}
    </ul>
  {:else if !loading}
    <p class="text-[0.88rem] text-text-muted">{$_("history.none", { values: { user: current?.liveUser ?? "liveuser" } })}</p>
  {/if}

  <div class="flex flex-wrap gap-2">
    <button
      class="flex items-center gap-2 px-4 py-2 rounded bg-primary hover:bg-primary-hover text-text-bright font-semibold text-[0.85rem]"
      on:click={openFolder}
    >
      <FolderOpen size={15} />
      {$_("history.open")}
    </button>
    <button
      class="flex items-center gap-2 px-4 py-2 rounded border border-border text-text hover:bg-surface-2 text-[0.85rem] disabled:opacity-40"
      disabled={loading || !$selectedEdition}
      on:click={() => load($selectedEdition)}
    >
      <RefreshCw size={15} />
      {$_("history.reload")}
    </button>
  </div>
  {#if failed}
    <p class="text-[0.8rem] text-danger">{failed}</p>
  {/if}
</div>
