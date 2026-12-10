<script lang="ts">
  import { _, locale } from "svelte-i18n";
  import { CheckCircle, AlertTriangle, Ban, Circle, Play } from "lucide-svelte";
  import { api } from "../lib/api";
  import { isJobRunning, jobs, STAGES, stageStates, type StageState } from "../lib/jobs";
  import { editions, selectedEdition } from "../lib/edition";
  import { report, type FileInfo } from "../lib/report";
  import { formatBytes, formatDate } from "../lib/format";
  import InfoList from "../components/InfoList.svelte";
  import ListBox from "../components/ListBox.svelte";
  import Fold from "../components/Fold.svelte";
  import Modal from "../components/Modal.svelte";

  let failed = "";
  $: current = $editions.find((e) => e.codename === $selectedEdition);

  // The version of this ISO: the one of the edition until it is changed here.
  const VERSION = /^[0-9A-Za-z.-]+$/;
  let version = "";
  let versionOf = "";
  $: if (current && current.codename !== versionOf) {
    versionOf = current.codename;
    version = current.version;
    edited = {};
  }
  $: versionOk = VERSION.test(version);

  // The date of the release goes in the metainfo of the distribution, with the version.
  const DATE = /^\d{4}-\d{2}-\d{2}$/;
  let releaseDate = new Date().toISOString().slice(0, 10);
  $: dateOk = DATE.test(releaseDate);

  // The files that carry the version and the identity, as the build writes them in the copy.
  let identity: { path: string; text: string }[] = [];
  let identityFailed = "";
  async function loadIdentity(codename: string, version: string, date: string) {
    try {
      identity = await api.invoke<{ path: string; text: string }[]>("preview_identity", { codename, version, releaseDate: date });
      identityFailed = "";
    } catch (error) {
      identity = [];
      identityFailed = String(error);
    }
  }
  $: if (current && versionOk && dateOk) loadIdentity(current.codename, version, releaseDate);

  // What the user edited, by path: the build writes it as it is. Nothing here until a file is changed.
  let edited: Record<string, string> = {};
  const shown = (file: { path: string; text: string }) => edited[file.path] ?? file.text;
  function edit(file: { path: string; text: string }, text: string) {
    if (text === file.text) restore(file.path);
    else edited = { ...edited, [file.path]: text };
  }
  function restore(path: string) {
    const { [path]: _gone, ...rest } = edited;
    edited = rest;
  }
  const rowsOf = (text: string) => Math.min(Math.max(text.split("\n").length, 2), 16);
  $: isoPath = current
    ? `/home/${current.liveUser}/${current.iso.fileName.replace("{codename}", current.codename).replace("{version}", version)}`
    : "";
  $: r = $report;
  $: job = $jobs[$jobs.length - 1];
  $: states = stageStates(job);

  // A check that fails stops the build before it starts (the backend checks it again).
  $: blocked = !!r?.checks.some((c) => c.state === "fail");

  // The build runs as administrator and makes real changes: it is asked first. The bar at
  // the bottom shows what the helper does while it runs and after it.
  let confirming = false;
  async function build() {
    confirming = false;
    if (!current || !versionOk || !dateOk || blocked) return;
    failed = "";
    try {
      await api.invoke("start_build", { edition: current.codename, version, releaseDate, identityFiles: edited });
    } catch (error) {
      failed = String(error);
    }
  }

  const ICONS: Record<StageState, typeof Circle> = { idle: Circle, running: Play, done: CheckCircle, failed: AlertTriangle, cancelled: Ban };
  const COLORS: Record<StageState, string> = {
    idle: "text-text-muted/60",
    running: "text-primary",
    done: "text-success",
    failed: "text-danger",
    cancelled: "text-text-muted",
  };

  // --- What is behind the stages, for whoever wants to see it ------------------------------

  const found = (yes: boolean) => (yes ? $_("report.initrd.found") : $_("report.initrd.missing"));
  const fileInfo = (info: FileInfo | null, none: string, lang: string | null | undefined) =>
    info ? `${formatBytes(info.size)} · ${formatDate(info.modified, lang ?? undefined)}` : none;

  $: initrd = r?.initrd;
  $: iso = r?.iso;
  $: rows =
    r && initrd && iso
      ? ([
          [$_("report.initrd.kernel"), r.kernel],
          [$_("report.initrd.storage"), initrd.storageDrivers.join(", ")],
          [$_("report.initrd.graphics"), initrd.gpuDrivers.join(", ")],
          [$_("report.initrd.input"), initrd.inputDrivers.join(", ")],
          ["/home/iso", iso.treeExists ? $_("report.iso.treeValue", { values: { present: String(iso.staticPresent), total: String(iso.staticTotal) } }) : $_("report.iso.treeNone")],
          ["/home/iso/boot/initrd.img", fileInfo(initrd.treeInitrd, $_("report.initrd.noCurrent"), $locale)],
          ["/home/iso/live/filesystem.squashfs", fileInfo(iso.squashfs, $_("report.iso.none"), $locale)],
          [$_("report.copy.workDir"), "/home/live-build"],
        ] as [string, string][])
      : [];

  $: firmware = (initrd?.firmware ?? []).map((f) => `${f.path}   ${found(f.found)}`);
  $: rules = current?.rsyncFilters ?? [];
  $: user = current?.liveUser ?? "";
  $: cleanup = current ? [...current.desktop.cleanupHome.map((p) => `~/${p}`), ...current.desktop.cleanupRoot] : [];
</script>

<div class="flex flex-col gap-5 max-w-[820px]">
  {#if current}
    <div class="flex flex-wrap gap-4">
      <label class="flex flex-col gap-1 w-[200px]">
        <span class="text-[0.78rem] text-text-muted">{$_("build.version")}</span>
        <input
          class="w-full bg-surface-2 border rounded px-3 py-2 text-[0.85rem] text-text-bright font-mono outline-none focus-visible:ring-2 focus-visible:ring-primary/60 {versionOk ? 'border-border' : 'border-danger'}"
          type="text"
          bind:value={version}
        />
      </label>
      <label class="flex flex-col gap-1 w-[200px]">
        <span class="text-[0.78rem] text-text-muted">{$_("build.date")}</span>
        <input
          class="w-full bg-surface-2 border rounded px-3 py-2 text-[0.85rem] text-text-bright font-mono outline-none focus-visible:ring-2 focus-visible:ring-primary/60 {dateOk ? 'border-border' : 'border-danger'}"
          type="text"
          placeholder="2027-01-15"
          bind:value={releaseDate}
        />
      </label>
    </div>
  {/if}

  {#if current && r}
    <p class="text-[0.9rem] text-text leading-relaxed">
      {$_("build.summary", {
        values: {
          path: isoPath,
          used: r.used !== null ? formatBytes(r.used) : "-",
          free: r.free !== null ? formatBytes(r.free) : "-",
        },
      })}
    </p>
  {/if}

  <ol class="flex flex-col rounded border border-border bg-surface divide-y divide-border">
    {#each STAGES as stage, i}
      <li class="flex items-center gap-3 px-5 py-3">
        <svelte:component this={ICONS[states[i]]} size={20} class="shrink-0 {COLORS[states[i]]}" />
        <div class="min-w-0">
          <p class="text-[0.9rem] font-semibold {states[i] === 'idle' ? 'text-text' : 'text-text-bright'}">{$_(`build.stage.${stage.id}.title`)}</p>
          <p class="text-[0.78rem] text-text-muted">{$_(`build.stage.${stage.id}.text`)}</p>
        </div>
      </li>
    {/each}
  </ol>

  {#if job?.status === "done"}
    <p class="text-[0.85rem] text-text-bright">{$_("build.finished")}</p>
  {:else if job?.status === "failed"}
    <p class="text-[0.85rem] text-text-bright">{$_("build.buildFailed")}</p>
  {:else if job?.status === "cancelled"}
    <p class="text-[0.85rem] text-text-muted">{$_("build.buildCancelled")}</p>
  {/if}

  <div class="flex flex-col gap-2">
    <div>
      <button
        class="flex items-center gap-2 px-5 py-2 rounded bg-primary hover:bg-primary-hover text-text-bright font-semibold text-[0.88rem] disabled:opacity-40 disabled:cursor-not-allowed"
        disabled={!current || !versionOk || !dateOk || blocked || $isJobRunning}
        on:click={() => (confirming = true)}
      >
        <Play size={16} />
        {$_("build.start")}
      </button>
    </div>
    <p class="text-[0.78rem] text-text-muted leading-relaxed">{$_("build.hint")}</p>
    {#if blocked}
      <p class="text-[0.82rem] text-danger">{$_("build.blocked")}</p>
    {/if}
    {#if failed}
      <p class="text-[0.82rem] text-danger">{failed}</p>
    {/if}
  </div>

  {#if current && versionOk && dateOk}
    <div class="flex flex-col gap-3">
      <p class="text-[0.9rem] text-text leading-relaxed">
        {$_("build.identitySummary", { values: { name: current.name, version, date: releaseDate } })}
      </p>
      <h3 class="text-[0.85rem] font-semibold text-text-bright">{$_("build.identityTitle")}</h3>
      {#each identity as file (file.path)}
        <div class="flex flex-col gap-1">
          <div class="flex items-center justify-between gap-3">
            <span class="text-[0.78rem] text-text-muted font-mono">{file.path}</span>
            {#if edited[file.path] !== undefined}
              <span class="flex items-center gap-3 text-[0.78rem]">
                <span class="text-warning">{$_("build.identityModified")}</span>
                <button class="text-primary hover:underline" on:click={() => restore(file.path)}>{$_("build.identityRestore")}</button>
              </span>
            {/if}
          </div>
          <textarea
            class="w-full bg-surface-2 border border-border rounded px-3 py-2 text-[0.8rem] text-text-bright font-mono leading-snug outline-none resize-y focus-visible:ring-2 focus-visible:ring-primary/60"
            rows={rowsOf(shown(file))}
            spellcheck="false"
            value={shown(file)}
            on:input={(e) => edit(file, e.currentTarget.value)}
          ></textarea>
        </div>
      {/each}
      <p class="text-[0.78rem] text-text-muted leading-relaxed">{$_("build.identityText")}</p>
    </div>
  {/if}
  {#if identityFailed}
    <p class="text-[0.82rem] text-danger">{identityFailed}</p>
  {/if}

  {#if current && r}
    <Fold title={$_("build.details")}>
      <InfoList {rows} />
      <ListBox title={$_("report.initrd.firmware")} lines={firmware} max={160} />
      <ListBox title={$_("report.copy.rulesTitle", { values: { count: String(rules.length) } })} lines={rules} max={200} />
      <ListBox
        title={$_("report.copy.cleanupTitle", { values: { user } })}
        lines={cleanup.length ? cleanup : [$_("report.copy.nothing")]}
        max={160}
      />
    </Fold>
  {/if}
</div>

{#if confirming && current}
  <Modal
    variant="danger"
    title={$_("build.confirmTitle", { values: { edition: current.name } })}
    confirmLabel={$_("build.confirmButton")}
    maxWidth={520}
    onConfirm={build}
    onClose={() => (confirming = false)}
  >
    <p class="text-[0.88rem] text-text leading-relaxed">{$_("build.confirmText", { values: { path: isoPath } })}</p>
  </Modal>
{/if}
