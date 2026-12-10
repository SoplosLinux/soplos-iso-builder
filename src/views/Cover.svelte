<script lang="ts">
  import { getContext } from "svelte";
  import { _, locale } from "svelte-i18n";
  import { LayoutDashboard, Wand, CheckCircle, AlertTriangle, Wrench, Sun, Moon, Globe, Server, HardDrive, Wifi } from "lucide-svelte";
  import { report } from "../lib/report";
  import { editions, selectedEdition } from "../lib/edition";
  import { theme, toggleTheme } from "../lib/theme";
  import { SUPPORTED_LOCALES, LOCALE_NAMES, setLocale, type SupportedLocale } from "../i18n";

  // The first screen: what the builder is, what it needs, and the way in for the users, who
  // make an edition of their own. The official ISOs of Soplos show only after Ctrl+Shift+D.
  export let onManager: () => void;
  export let onPrepare: () => void;
  export let showOfficial = false;
  export let onOfficial: () => void = () => {};
  export let appVersion = "";

  const openAbout = getContext<() => void>("openAbout");

  $: current = $editions.find((e) => e.codename === $selectedEdition);
  $: user = current?.liveUser ?? "liveuser";
  $: todo = ($report?.fixes ?? []).filter((f) => f.required).length;
  // The state of the system is shown for an edition of the community only, never for Boro,
  // Tyron or Tyson, which have their own section.
  $: community = !!current && !current.official;
  $: cleanVersion = appVersion.replace(/-\d+(?=-|$)/, "");

  function onLanguageChange(e: Event) {
    setLocale((e.currentTarget as HTMLSelectElement).value as SupportedLocale);
  }
</script>

<div class="h-full flex flex-col">
  <div
    class="shrink-0 px-10 pt-10 pb-8 border-b border-border"
    style="background: linear-gradient(rgba(20, 20, 22, 0.62), rgba(20, 20, 22, 0.9)),
      url('/assets/hero/iso-builder-background.jpg'); background-size: cover; background-position: center;"
    data-tauri-drag-region
  >
    <div class="max-w-[900px] mx-auto flex items-center gap-5" data-tauri-drag-region>
      <img src="/assets/icons/iso-builder.png" alt="" class="w-[72px] h-[72px] object-contain shrink-0" />
      <div class="min-w-0">
        <h1 class="text-[1.8rem] font-bold text-white leading-tight">Soplos ISO Builder</h1>
        <p class="text-[0.95rem] text-white/85 mt-1 leading-relaxed">{$_("cover.tagline")}</p>
      </div>
    </div>
  </div>

  <div class="content-scroll flex-1 overflow-y-auto px-10 py-8">
    <div class="max-w-[900px] mx-auto flex flex-col gap-7">
      <!-- What the builder needs, before anything else. -->
      <div>
        <h2 class="text-[0.72rem] font-semibold tracking-[0.08em] uppercase text-text-muted/70 mb-3">{$_("cover.needs")}</h2>
        <div class="grid grid-cols-3 gap-3">
          <div class="flex gap-3 rounded border border-border bg-surface px-4 py-3">
            <Server size={20} class="shrink-0 text-primary mt-0.5" />
            <p class="text-[0.82rem] text-text leading-relaxed">{$_("cover.needVm", { values: { user } })}</p>
          </div>
          <div class="flex gap-3 rounded border border-border bg-surface px-4 py-3">
            <HardDrive size={20} class="shrink-0 text-primary mt-0.5" />
            <p class="text-[0.82rem] text-text leading-relaxed">{$_("cover.needSpace")}</p>
          </div>
          <div class="flex gap-3 rounded border border-border bg-surface px-4 py-3">
            <Wifi size={20} class="shrink-0 text-primary mt-0.5" />
            <p class="text-[0.82rem] text-text leading-relaxed">{$_("cover.needNet")}</p>
          </div>
        </div>
      </div>

      <!-- The way in of the users and, after Ctrl+Shift+D, the official ISOs. -->
      <div class="grid {showOfficial ? 'grid-cols-2' : 'grid-cols-1'} gap-4">
        <button
          class="group flex flex-col gap-3 text-left rounded-lg border border-border bg-surface px-6 py-6 hover:border-primary hover:bg-primary/10 transition-colors"
          on:click={onManager}
        >
          <div class="w-12 h-12 rounded-lg grid place-items-center bg-primary/15 text-primary">
            <Wand size={26} />
          </div>
          <p class="text-[1.15rem] font-bold text-text-bright">{$_("cover.wizard.title")}</p>
          <p class="text-[0.85rem] text-text leading-relaxed">{$_("cover.wizard.text")}</p>
        </button>
        {#if showOfficial}
          <button
            class="group flex flex-col gap-3 text-left rounded-lg border border-border bg-surface px-6 py-6 hover:border-primary hover:bg-primary/10 transition-colors"
            on:click={onOfficial}
          >
            <div class="w-12 h-12 rounded-lg grid place-items-center bg-primary/15 text-primary">
              <LayoutDashboard size={26} />
            </div>
            <p class="text-[1.15rem] font-bold text-text-bright">{$_("official.title")}</p>
            <p class="text-[0.85rem] text-text leading-relaxed">{$_("official.intro")}</p>
          </button>
        {/if}
      </div>

      <!-- The state of this system, in one line, with the way to fix it. -->
      {#if $report && community}
        <div class="flex flex-wrap items-center gap-3 rounded border border-border bg-surface px-5 py-3">
          <svelte:component this={todo ? AlertTriangle : CheckCircle} size={20} class="shrink-0 {todo ? 'text-warning' : 'text-success'}" />
          <p class="flex-1 min-w-[200px] text-[0.88rem] text-text-bright">
            {todo ? $_("cover.todo", { values: { count: String(todo) } }) : $_("cover.ready")}
            {#if current}<span class="text-text-muted"> · {current.name}</span>{/if}
          </p>
          {#if todo}
            <button
              class="flex items-center gap-2 px-4 py-1.5 rounded bg-primary hover:bg-primary-hover text-text-bright font-semibold text-[0.82rem]"
              on:click={onPrepare}
            >
              <Wrench size={14} />
              {$_("cover.prepare")}
            </button>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <div class="shrink-0 flex items-center gap-3 px-6 py-2.5 border-t border-border bg-panel">
    <Globe size={13} class="text-text-muted shrink-0" />
    <select
      class="appearance-none bg-surface-2 border border-border rounded px-1.5 py-1 text-[0.7rem] text-text-bright outline-none focus-visible:ring-2 focus-visible:ring-primary/60"
      value={$locale}
      title={$_("sidebar.interfaceLanguage")}
      on:change={onLanguageChange}
    >
      {#each SUPPORTED_LOCALES as code}
        <option value={code}>{LOCALE_NAMES[code]}</option>
      {/each}
    </select>
    <button
      class="p-1 rounded text-text-muted hover:bg-surface hover:text-text-bright"
      on:click={toggleTheme}
      title={$theme === "dark" ? $_("sidebar.switchToLight") : $_("sidebar.switchToDark")}
      aria-label={$theme === "dark" ? $_("sidebar.switchToLight") : $_("sidebar.switchToDark")}
    >
      <svelte:component this={$theme === "dark" ? Moon : Sun} size={14} />
    </button>
    <span class="flex-1"></span>
    <button class="text-[0.68rem] text-text-muted hover:text-text-bright hover:underline" on:click={openAbout} title={$_("sidebar.aboutTooltip")}>
      Soplos ISO Builder {cleanVersion}
    </button>
  </div>
</div>
