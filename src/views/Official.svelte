<script lang="ts">
  import { onMount } from "svelte";
  import { _, locale } from "svelte-i18n";
  import { Save, RotateCcw, Play, Disc, FolderOpen, RefreshCw, ChevronDown, Package, Monitor, Power, Copy, IdCard, CheckCircle, Circle, AlertTriangle, Ban, Loader } from "lucide-svelte";
  import { api } from "../lib/api";
  import { isJobRunning, jobs, jobKey, lastStep } from "../lib/jobs";
  import { formatBytes, formatDate } from "../lib/format";
  import Modal from "../components/Modal.svelte";
  import Select from "../components/Select.svelte";
  import Switch from "../components/Switch.svelte";

  // The official ISOs (Boro, Tyron, Tyson), built from this machine as it is. The page is a
  // summary, one line for each part of the build; a part opens only to change it.
  export let detected = "";

  interface Config {
    codename: string;
    version: string;
    isoName: string;
    volumeId: string;
    outputDir: string;
    owner: string;
    hostname: string;
    liveUser: string;
    dconfToSkel: boolean;
    dconfUser: string;
    filesToSkel: boolean;
    skelUser: string;
    skelFiles: string[];
    skelLinks: string[];
    skelClean: boolean;
    dconfToLiveUser: boolean;
    makeInitrd: boolean;
    excludes: string[];
    includes: string[];
    cleanup: string[];
    checkGdm: boolean;
    removeBuilder: boolean;
    compression: string;
    releaseDate: string;
    identity: Record<string, string>;
    rulesVersion: number;
  }
  interface SystemFile {
    path: string;
    text: string | null;
  }
  interface IsoFile {
    path: string;
    size: number;
    modified: number;
  }

  const EDITIONS = [
    { codename: "boro", name: "Soplos Linux Boro", desktop: "GNOME" },
    { codename: "tyron", name: "Soplos Linux Tyron", desktop: "Xfce" },
    { codename: "tyson", name: "Soplos Linux Tyson", desktop: "Plasma" },
    { codename: "sway", name: "Soplos Linux Sway", desktop: "Sway" },
  ];
  const COMPRESSIONS = ["xz", "zstd", "gzip", "lz4"];

  let codename = EDITIONS.some((e) => e.codename === detected) ? detected : "boro";
  let config: Config | null = null;
  let savedText = "";
  let failed = "";
  let notice = "";

  // The lists are edited as text, one entry per line.
  let excludesText = "";
  let includesText = "";
  let cleanupText = "";
  let skelFilesText = "";
  let skelLinksText = "";

  // The identity files of this machine with the version of the ISO in them; the ones in `mine`
  // are written with the user's text instead.
  let system: SystemFile[] = [];
  let mine: Record<string, string> = {};
  let editing = "";

  // The part that is open, "" when all are closed.
  let open = "";
  const toggle = (part: string) => (open = open === part ? "" : part);

  let isos: IsoFile[] = [];
  let confirmBuild = false;
  let confirmReset = false;

  const lines = (text: string) =>
    text
      .split("\n")
      .map((l) => l.trim())
      .filter((l) => l.length > 0);

  function fill(c: Config) {
    config = c;
    excludesText = c.excludes.join("\n");
    includesText = c.includes.join("\n");
    cleanupText = c.cleanup.join("\n");
    skelFilesText = c.skelFiles.join("\n");
    skelLinksText = c.skelLinks.join("\n");
    mine = { ...c.identity };
    editing = "";
    savedText = JSON.stringify(current());
  }

  // The settings as they are in the window now.
  function current(): Config | null {
    if (!config) return null;
    return {
      ...config,
      // The ISO belongs to the live user, as in the scripts.
      owner: config.liveUser,
      excludes: lines(excludesText),
      includes: lines(includesText),
      cleanup: lines(cleanupText),
      skelFiles: lines(skelFilesText),
      skelLinks: lines(skelLinksText),
      // A file opened and left as it was still follows the version.
      identity: Object.fromEntries(Object.entries(mine).filter(([path, text]) => text !== systemText(path))),
    };
  }

  // Every field is named here so the check runs again when any of them changes.
  $: edited =
    config !== null &&
    [config, excludesText, includesText, cleanupText, skelFilesText, skelLinksText, mine].length > 0 &&
    JSON.stringify(current()) !== savedText;
  $: edition = EDITIONS.find((e) => e.codename === codename)!;
  // Boro saves the settings of GNOME (dconf) and its files; the others, the files of their desktop.
  $: gnome = codename === "boro";
  $: isoFile = config ? config.isoName.replaceAll("{version}", config.version) : "";
  $: isoPath = config ? `${config.outputDir.replace(/\/+$/, "")}/${isoFile}` : "";
  $: mineCount = [mine, system].length && Object.entries(mine).filter(([path, text]) => text !== systemText(path)).length;
  const isMine = (path: string) => path in mine && mine[path] !== systemText(path);

  // The line of each part, as it is now.
  $: desktopSummary = !config
    ? ""
    : gnome && config.dconfToSkel
      ? $_("official.desktop.summaryGnome", { values: { user: config.dconfUser } })
      : !gnome && config.filesToSkel
        ? $_("official.desktop.summaryFiles", { values: { count: String(lines(skelFilesText).length), user: config.skelUser } })
        : $_("official.desktop.summaryOff");
  $: bootSummary = config?.makeInitrd ? $_("official.boot.summaryOn") : $_("official.boot.summaryOff");
  $: copySummary = $_("official.copy.summary", {
    values: { excludes: String(lines(excludesText).length), cleanup: String(lines(cleanupText).length) },
  });
  $: identitySummary = mineCount
    ? $_("official.identity.summarySome", { values: { count: String(mineCount) } })
    : $_("official.identity.summaryNone", { values: { version: config?.version ?? "" } });

  async function loadIdentity(version: string, releaseDate: string) {
    try {
      system = await api.invoke<SystemFile[]>("official_identity", { version, releaseDate });
    } catch {
      system = [];
    }
  }
  // The files follow the version and the date as they are typed.
  $: identityKey = config ? `${config.version}|${config.releaseDate}` : "";
  $: if (identityKey && config) void loadIdentity(config.version, config.releaseDate);

  async function load(name: string) {
    failed = "";
    notice = "";
    open = "";
    try {
      fill(await api.invoke<Config>("official_config", { codename: name }));
    } catch (error) {
      config = null;
      failed = String(error);
    }
    void loadIsos(name);
  }

  async function loadIsos(name: string) {
    try {
      isos = await api.invoke<IsoFile[]>("list_official_isos", { codename: name });
    } catch {
      isos = [];
    }
  }

  function choose(name: string) {
    if (name === codename || $isJobRunning) return;
    codename = name;
    void load(name);
  }

  async function save() {
    const c = current();
    if (!c) return;
    failed = "";
    try {
      await api.invoke("save_official_config", { config: c });
      fill(c);
      notice = $_("official.saved");
    } catch (error) {
      failed = String(error);
    }
  }

  async function reset() {
    confirmReset = false;
    failed = "";
    try {
      fill(await api.invoke<Config>("reset_official_config", { codename }));
      notice = "";
    } catch (error) {
      failed = String(error);
    }
  }

  async function build() {
    confirmBuild = false;
    const c = current();
    if (!c) return;
    failed = "";
    builtPhases = phasesOf(c);
    try {
      await api.invoke("start_official_build", { config: c });
      fill(c);
    } catch (error) {
      failed = String(error);
    }
  }

  const systemText = (path: string) => system.find((f) => f.path === path)?.text ?? "";

  function editIdentity(path: string) {
    if (!(path in mine)) mine = { ...mine, [path]: systemText(path) };
    editing = editing === path ? "" : path;
  }

  function useSystem(path: string) {
    const { [path]: _gone, ...rest } = mine;
    mine = rest;
    if (editing === path) editing = "";
  }

  async function openFolder() {
    failed = "";
    try {
      await api.invoke("open_official_folder", { codename });
    } catch (error) {
      failed = String(error);
    }
  }

  // The phases a build goes through, as the helper names them (helper/official.rs), and how
  // far the last build went.
  type PhaseState = "idle" | "running" | "done" | "failed" | "cancelled";
  const phasesOf = (c: Config) =>
    [
      gnome && c.dconfToSkel ? "dconf" : "",
      !gnome && c.filesToSkel ? "skel" : "",
      c.makeInitrd ? "initrd" : "",
      "copy",
      "squashfs",
      "iso",
    ].filter(Boolean);
  let builtPhases: string[] = [];
  $: buildJob = [...$jobs].reverse().find((j) => jobKey(j.title) === "build");
  $: phases = builtPhases.length ? builtPhases : config ? phasesOf(config) : [];
  $: reached = buildJob ? phases.indexOf(lastStep(buildJob.lines)) : -1;
  $: phaseStates = phases.map((_, i): PhaseState => {
    if (!buildJob) return "idle";
    if (buildJob.status === "done") return "done";
    const here: PhaseState = buildJob.status === "running" ? "running" : buildJob.status;
    if (reached < 0) return i === 0 ? here : "idle";
    return i < reached ? "done" : i === reached ? here : "idle";
  });
  const PHASE_ICONS = { idle: Circle, running: Loader, done: CheckCircle, failed: AlertTriangle, cancelled: Ban };
  const PHASE_COLORS = {
    idle: "text-text-muted/60",
    running: "text-primary animate-spin",
    done: "text-success",
    failed: "text-danger",
    cancelled: "text-text-muted",
  };

  // A build that ends leaves a new ISO in the folder.
  let wasRunning = false;
  $: {
    if (wasRunning && !$isJobRunning) void loadIsos(codename);
    wasRunning = $isJobRunning;
  }

  onMount(() => void load(codename));

  const input =
    "w-full bg-surface-2 border border-border rounded px-3 py-2 text-[0.85rem] text-text-bright font-mono outline-none focus-visible:ring-2 focus-visible:ring-primary/60";
  const area =
    "w-full bg-surface-2 border border-border rounded px-3 py-2 text-[0.8rem] text-text-bright font-mono leading-relaxed outline-none focus-visible:ring-2 focus-visible:ring-primary/60 resize-y";
  const small = "text-[0.78rem] text-text-muted";
  const rowsOf = (text: string, min = 3, max = 12) => Math.min(Math.max(text.split("\n").length, min), max);
</script>

<div class="flex flex-col gap-5 max-w-[860px]">
  <!-- The edition. -->
  <div class="grid grid-cols-3 gap-3">
    {#each EDITIONS as e}
      <button
        class="flex flex-col text-left rounded-lg border px-4 py-3 transition-colors disabled:cursor-not-allowed {e.codename === codename
          ? 'border-primary bg-primary/10'
          : 'border-border bg-surface hover:border-primary/60'}"
        disabled={$isJobRunning && e.codename !== codename}
        on:click={() => choose(e.codename)}
      >
        <span class="text-[0.95rem] font-bold text-text-bright">{e.name}</span>
        <span class="text-[0.75rem] text-text-muted">{e.desktop}{e.codename === detected ? ` · ${$_("official.thisSystem")}` : ""}</span>
      </button>
    {/each}
  </div>

  {#if failed}
    <p class="rounded border border-danger/50 bg-danger/10 px-4 py-2.5 text-[0.82rem] text-danger whitespace-pre-wrap">{failed}</p>
  {/if}

  {#if config}
    <!-- What will be built, and the way to build it. -->
    <div class="flex flex-wrap items-center gap-3 rounded-lg border border-border bg-surface px-5 py-4">
      <div class="flex-1 min-w-[240px]">
        <p class="text-[1.05rem] font-bold text-text-bright">{edition.name} {config.version}</p>
        <p class="text-[0.8rem] font-mono text-text-muted truncate">{isoPath}</p>
      </div>
      {#if edited || notice}
        <span class="text-[0.78rem] {edited ? 'text-warning' : 'text-text-muted'}">{edited ? $_("official.unsaved") : notice}</span>
      {/if}
      {#if edited}
        <button
          class="flex items-center gap-2 px-3 py-2 rounded border border-border text-text-bright hover:bg-surface-2 text-[0.82rem]"
          disabled={$isJobRunning}
          on:click={save}
        >
          <Save size={14} />
          {$_("official.save")}
        </button>
      {/if}
      <button
        class="flex items-center gap-2 px-4 py-2 rounded bg-primary hover:bg-primary-hover text-text-bright font-semibold text-[0.85rem] disabled:opacity-40"
        disabled={$isJobRunning}
        on:click={() => (confirmBuild = true)}
      >
        <Play size={14} />
        {$_("official.build")}
      </button>
    </div>

    <!-- The phases of the build that runs or ran last, and how far it is. -->
    {#if buildJob}
      <div class="flex flex-col gap-3 rounded-lg border border-border bg-surface px-5 py-4">
        <div class="flex flex-wrap gap-x-5 gap-y-2">
          {#each phases as phase, i}
            <span class="flex items-center gap-1.5 text-[0.82rem] {phaseStates[i] === 'idle' ? 'text-text-muted' : 'text-text-bright'}">
              <svelte:component this={PHASE_ICONS[phaseStates[i]]} size={15} class={PHASE_COLORS[phaseStates[i]]} />
              {$_(`official.phases.${phase}`)}
            </span>
          {/each}
        </div>
        {#if buildJob.status === "running" || buildJob.status === "done"}
          <div class="flex items-center gap-3">
            <div class="flex-1 h-2 rounded-full bg-surface-2 overflow-hidden">
              <div
                class="h-full bg-primary transition-[width] duration-500"
                style="width: {buildJob.status === 'done' ? 100 : (buildJob.percent ?? 0)}%"
              ></div>
            </div>
            <span class="w-10 text-right text-[0.78rem] font-mono text-text-muted">{buildJob.status === "done" ? 100 : (buildJob.percent ?? 0)}%</span>
          </div>
        {/if}
      </div>
    {/if}

    <!-- One line for each part of the build. -->
    <div class="flex flex-col rounded-lg border border-border bg-surface divide-y divide-border">
      {#each [
        { id: "iso", icon: Package, title: $_("official.iso.heading"), summary: `${isoFile} · ${config.compression}` },
        { id: "desktop", icon: Monitor, title: $_("official.desktop.heading"), summary: desktopSummary },
        { id: "boot", icon: Power, title: $_("official.boot.heading"), summary: bootSummary },
        { id: "copy", icon: Copy, title: $_("official.copy.heading"), summary: copySummary },
        { id: "identity", icon: IdCard, title: $_("official.identity.heading"), summary: identitySummary },
      ] as part (part.id)}
        <div>
          <button class="w-full flex items-center gap-3 px-5 py-3 text-left hover:bg-surface-2/50" on:click={() => toggle(part.id)}>
            <svelte:component this={part.icon} size={18} class="shrink-0 text-primary" />
            <span class="w-[190px] shrink-0 text-[0.88rem] font-semibold text-text-bright">{part.title}</span>
            <span class="flex-1 min-w-0 truncate text-[0.82rem] text-text">{part.summary}</span>
            <span class="flex items-center gap-1 text-[0.78rem] text-primary shrink-0">
              {open === part.id ? $_("official.close") : $_("official.change")}
              <ChevronDown size={14} class="transition-transform {open === part.id ? 'rotate-180' : ''}" />
            </span>
          </button>

          {#if open === part.id}
            <div class="flex flex-col gap-4 px-5 pb-5 pt-1 bg-dark/20">
              {#if part.id === "iso"}
                <div class="grid grid-cols-2 gap-3">
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.version")}</span>
                    <input class={input} bind:value={config.version} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.date")}</span>
                    <input class={input} placeholder="2027-01-15" bind:value={config.releaseDate} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.name")}</span>
                    <input class={input} bind:value={config.isoName} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.folder")}</span>
                    <input class={input} bind:value={config.outputDir} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.volume")}</span>
                    <input class={input} bind:value={config.volumeId} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.hostname")}</span>
                    <input class={input} bind:value={config.hostname} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.liveUser")}</span>
                    <input class={input} bind:value={config.liveUser} />
                  </label>
                  <div class="flex flex-col gap-1">
                    <span class={small}>{$_("official.iso.compression")}</span>
                    <Select bind:value={config.compression} options={COMPRESSIONS} label={$_("official.iso.compression")} />
                  </div>
                </div>
              {:else if part.id === "desktop" && gnome}
                <Switch bind:checked={config.dconfToSkel} label={$_("official.desktop.gnome")} help={$_("official.desktop.gnomeHelp")} />
                {#if config.dconfToSkel}
                  <label class="flex items-center gap-2 {small}">
                    {$_("official.desktop.user")}
                    <input class="{input} max-w-[200px]" bind:value={config.dconfUser} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.desktop.fileList")}</span>
                    <textarea class={area} rows={rowsOf(skelFilesText)} spellcheck="false" bind:value={skelFilesText}></textarea>
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.desktop.links")}</span>
                    <textarea class={area} rows={rowsOf(skelLinksText, 2, 8)} spellcheck="false" bind:value={skelLinksText}></textarea>
                  </label>
                {/if}
                <Switch bind:checked={config.dconfToLiveUser} label={$_("official.desktop.live")} help={$_("official.desktop.liveHelp")} />
              {:else if part.id === "desktop"}
                <Switch bind:checked={config.filesToSkel} label={$_("official.desktop.files")} help={$_("official.desktop.filesHelp")} />
                {#if config.filesToSkel}
                  <label class="flex items-center gap-2 {small}">
                    {$_("official.desktop.user")}
                    <input class="{input} max-w-[200px]" bind:value={config.skelUser} />
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.desktop.fileList")}</span>
                    <textarea class={area} rows={rowsOf(skelFilesText)} spellcheck="false" bind:value={skelFilesText}></textarea>
                  </label>
                  <label class="flex flex-col gap-1">
                    <span class={small}>{$_("official.desktop.links")}</span>
                    <textarea class={area} rows={rowsOf(skelLinksText, 2, 8)} spellcheck="false" bind:value={skelLinksText}></textarea>
                  </label>
                  <Switch bind:checked={config.skelClean} label={$_("official.desktop.clean")} help={$_("official.desktop.cleanHelp")} />
                {/if}
              {:else if part.id === "boot"}
                <Switch bind:checked={config.makeInitrd} label={$_("official.boot.make")} help={$_("official.boot.makeHelp")} />
                <p class={small}>{$_("official.boot.tree")}</p>
              {:else if part.id === "copy"}
                <label class="flex flex-col gap-1">
                  <span class={small}>{$_("official.copy.excludes")}</span>
                  <textarea class={area} rows={rowsOf(excludesText, 6)} spellcheck="false" bind:value={excludesText}></textarea>
                </label>
                <label class="flex flex-col gap-1">
                  <span class={small}>{$_("official.copy.cleanup")}</span>
                  <textarea class={area} rows={rowsOf(cleanupText, 4)} spellcheck="false" bind:value={cleanupText}></textarea>
                </label>
                <label class="flex flex-col gap-1">
                  <span class={small}>{$_("official.copy.includes")}</span>
                  <textarea class={area} rows={rowsOf(includesText, 2, 6)} spellcheck="false" bind:value={includesText}></textarea>
                </label>
                <Switch bind:checked={config.removeBuilder} label={$_("official.copy.builder")} help={$_("official.copy.builderHelp")} />
                {#if gnome}
                  <Switch bind:checked={config.checkGdm} label={$_("official.copy.gdm")} help={$_("official.copy.gdmHelp")} />
                {/if}
              {:else if part.id === "identity"}
                <p class={small}>{$_("official.identity.help", { values: { version: config.version } })}</p>
                <ul class="flex flex-col rounded border border-border divide-y divide-border">
                  {#each system as file (file.path)}
                    <li class="flex flex-col gap-2 px-4 py-2.5">
                      <div class="flex items-center gap-3">
                        <span class="flex-1 min-w-0 truncate font-mono text-[0.8rem] text-text-bright">{file.path}</span>
                        <span class="text-[0.75rem] {isMine(file.path) ? 'text-primary' : 'text-text-muted'}">
                          {isMine(file.path)
                            ? $_("official.identity.mine")
                            : file.text === null
                              ? $_("official.identity.missing")
                              : $_("official.identity.asSystem", { values: { version: config.version } })}
                        </span>
                        {#if isMine(file.path)}
                          <button class="text-[0.75rem] text-text-muted hover:text-text-bright hover:underline" on:click={() => useSystem(file.path)}>
                            {$_("official.identity.undo")}
                          </button>
                        {/if}
                        <button class="text-[0.75rem] text-primary hover:underline" on:click={() => editIdentity(file.path)}>
                          {editing === file.path ? $_("official.close") : $_("official.identity.edit")}
                        </button>
                      </div>
                      {#if editing === file.path}
                        <textarea class={area} rows={rowsOf(mine[file.path] ?? "", 3, 14)} spellcheck="false" bind:value={mine[file.path]}></textarea>
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>

    <!-- The ISOs already made. -->
    <div class="flex flex-col gap-2">
      <div class="flex items-center gap-3">
        <h3 class="flex-1 text-[0.72rem] font-semibold tracking-[0.08em] uppercase text-text-muted/80">
          {$_("official.isos.heading", { values: { folder: config.outputDir } })}
        </h3>
        <button class="p-1.5 rounded text-text-muted hover:bg-surface-2 hover:text-text-bright" title={$_("official.isos.reload")} on:click={() => loadIsos(codename)}>
          <RefreshCw size={14} />
        </button>
        <button class="flex items-center gap-1.5 px-3 py-1.5 rounded border border-border text-text hover:bg-surface-2 text-[0.78rem]" on:click={openFolder}>
          <FolderOpen size={14} />
          {$_("official.isos.open")}
        </button>
      </div>
      {#if isos.length}
        <ul class="flex flex-col rounded border border-border bg-surface divide-y divide-border">
          {#each isos as iso}
            <li class="flex items-center gap-3 px-4 py-2.5">
              <Disc size={18} class="shrink-0 text-primary" />
              <span class="flex-1 min-w-0 truncate font-mono text-[0.8rem] text-text-bright">{iso.path}</span>
              <span class="text-[0.75rem] text-text-muted">{formatBytes(iso.size)} · {formatDate(iso.modified, $locale ?? undefined)}</span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class={small}>{$_("official.isos.none")}</p>
      {/if}
    </div>

    <div>
      <button
        class="flex items-center gap-2 px-3 py-1.5 rounded text-text-muted hover:bg-surface-2 hover:text-text-bright text-[0.78rem]"
        disabled={$isJobRunning}
        on:click={() => (confirmReset = true)}
      >
        <RotateCcw size={13} />
        {$_("official.reset")}
      </button>
    </div>
  {/if}
</div>

{#if confirmBuild && config}
  <Modal
    variant="danger"
    title={$_("official.buildTitle", { values: { name: edition.name, version: config.version } })}
    confirmLabel={$_("official.build")}
    onClose={() => (confirmBuild = false)}
    onConfirm={build}
  >
    {$_("official.buildText", { values: { path: isoPath } })}
  </Modal>
{/if}

{#if confirmReset}
  <Modal
    variant="warning"
    title={$_("official.resetTitle")}
    confirmLabel={$_("official.reset")}
    onClose={() => (confirmReset = false)}
    onConfirm={reset}
  >
    {$_("official.resetText", { values: { name: edition.name } })}
  </Modal>
{/if}
