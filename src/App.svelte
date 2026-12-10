<script lang="ts">
  import { setContext, onMount, type ComponentType } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { getVersion } from "@tauri-apps/api/app";
  import { _ } from "svelte-i18n";
  import { api } from "./lib/api";
  import { isJobRunning, initJobs, jobs, jobKey, type Job } from "./lib/jobs";
  import { selectedEdition, loadEditions } from "./lib/edition";
  import { report, loadReport } from "./lib/report";
  import Sidebar from "./components/Sidebar.svelte";
  import WindowControls from "./components/WindowControls.svelte";
  import AboutDialog from "./components/AboutDialog.svelte";
  import PageHero from "./components/PageHero.svelte";
  import JobBar from "./components/JobBar.svelte";
  import Edition from "./views/Edition.svelte";
  import Prepare from "./views/Prepare.svelte";
  import Build from "./views/Build.svelte";
  import History from "./views/History.svelte";
  import Cover from "./views/Cover.svelte";
  import Official from "./views/Official.svelte";
  import { House, Tag, Wrench, Hammer, History as HistoryIcon, Disc } from "lucide-svelte";

  const views: Record<string, ComponentType> = {
    edition: Edition,
    prepare: Prepare,
    build: Build,
    history: History,
    official: Official,
  };

  // The official ISOs of Soplos are for its developer: the page stays out of the sidebar
  // until Ctrl+Shift+D shows it, as the batch page of Kernel Installer.
  let officialVisible = false;

  // The program opens on its cover; the manager has its sections in the sidebar, and
  // the first of them takes back to the cover.
  let onCover = true;

  // Two sections that share nothing: the one of the users (the community) and the one of the
  // official ISOs. Each has its own sidebar; the cover leads to either of them.
  $: coverTab = { id: "cover", icon: House, label: $_("tabs.cover.label"), title: "" };
  $: communityTabs = [
    coverTab,
    { id: "edition", icon: Tag, label: $_("tabs.edition.label"), title: $_("tabs.edition.title") },
    { id: "prepare", icon: Wrench, label: $_("tabs.prepare.label"), title: $_("tabs.prepare.title") },
    { id: "build", icon: Hammer, label: $_("tabs.build.label"), title: $_("tabs.build.title") },
    { id: "history", icon: HistoryIcon, label: $_("tabs.history.label"), title: $_("tabs.history.title") },
  ];
  $: officialTabs = [coverTab, { id: "official", icon: Disc, label: $_("official.title"), title: $_("official.title") }];
  $: tabs = active === "official" ? officialTabs : communityTabs;

  let active = "edition";
  $: activeTab = tabs.find((t) => t.id === active) ?? tabs[1];
  $: ActiveView = views[activeTab.id];

  // How far the running build is, when it says it.
  $: runningPercent = [...$jobs].reverse().find((j) => j.status === "running")?.percent ?? null;

  // The end of a build is told by a notification of the desktop, with the ISO it made.
  const notified = new Set<number>();
  $: for (const job of $jobs) {
    if (job.status !== "running" && !notified.has(job.id) && jobKey(job.title) === "build") {
      notified.add(job.id);
      void notifyEnd(job);
    }
  }
  async function notifyEnd(job: Job) {
    const made = job.lines.map((l) => /The ISO is (\S+)/.exec(l)?.[1]).find(Boolean);
    const status = job.status as "done" | "failed" | "cancelled";
    try {
      await api.invoke("notify_desktop", {
        title: $_(`jobs.notify.${status}`),
        body: status === "done" && made ? made : $_("jobs.notify.seeLog"),
      });
    } catch {
      // A desktop without notifications: the bar of jobs still says it.
    }
  }

  // What is left to do before building, next to Prepare (the section of the community only).
  $: badges = { prepare: ($report?.fixes ?? []).filter((f) => f.required).length };

  // What the sections show of this system is read again when the edition changes.
  $: if ($selectedEdition) void loadReport($selectedEdition);

  // And when a job ends: a solution may have changed the system.
  let wasRunning = false;
  $: {
    if (wasRunning && !$isJobRunning && $selectedEdition) void loadReport($selectedEdition);
    wasRunning = $isJobRunning;
  }

  let appVersion = "";
  let envInfo: {
    desktopEnvironment: string;
    displayProtocol: string;
    edition: string;
  } | null = null;

  // With `decorations` off in tauri.conf.json (and `transparent` on) the system
  // draws no frame: the window is one card with rounded corners and the buttons
  // of the window float at its top right.
  let frameless = false;
  let maximized = false;

  // Whoever installs a package in a terminal and comes back finds the page up to date.
  function refresh() {
    if ($selectedEdition) void loadReport($selectedEdition);
  }

  onMount(() => {
    // Initialize job event listeners as early as possible so no events are lost.
    initJobs();
    window.addEventListener("focus", refresh);
    let unlisten: (() => void) | undefined;
    (async () => {
      try {
        appVersion = await getVersion();
      } catch {
        appVersion = "";
      }
      try {
        envInfo = await api.invoke("get_environment_info");
      } catch {
        envInfo = null;
      }
      // The edition of this system is the one chosen until another is.
      await loadEditions(envInfo?.edition ?? "", "");
      try {
        const win = getCurrentWindow();
        frameless = !(await win.isDecorated());
        if (frameless) {
          maximized = await win.isMaximized();
          unlisten = await win.onResized(async () => {
            maximized = await win.isMaximized();
          });
        }
      } catch {
        frameless = false;
      }
    })();
    return () => {
      unlisten?.();
      window.removeEventListener("focus", refresh);
    };
  });

  function select(id: string) {
    if (id === "cover") {
      onCover = true;
      return;
    }
    if (!views[id]) return;
    onCover = false;
    active = id;
    document.getElementById("main-scroll")?.scrollTo({ top: 0 });
  }

  let aboutOpen = false;
  setContext("navigate", select);
  setContext("openAbout", () => (aboutOpen = true));

  // F1 -> About, Ctrl+Q -> quit, Ctrl+1..9 -> sections, Ctrl+Tab -> next section,
  // Ctrl+Shift+D -> the page of the official ISOs.
  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "F1") {
      e.preventDefault();
      aboutOpen = true;
      return;
    }
    if (e.ctrlKey && (e.key === "q" || e.key === "Q")) {
      e.preventDefault();
      getCurrentWindow().close();
      return;
    }
    if (e.ctrlKey && e.shiftKey && (e.key === "d" || e.key === "D")) {
      e.preventDefault();
      // It only shows or hides the card of the official ISOs on the cover.
      officialVisible = !officialVisible;
      if (!officialVisible && active === "official") {
        active = "edition";
        select("cover");
      }
      return;
    }
    if (aboutOpen || onCover) return;
    if (e.ctrlKey && !e.altKey && e.key === "Tab") {
      e.preventDefault();
      const i = tabs.findIndex((t) => t.id === active);
      select(tabs[(i + (e.shiftKey ? -1 : 1) + tabs.length) % tabs.length].id);
      return;
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && /^[1-9]$/.test(e.key)) {
      const tab = tabs[Number(e.key) - 1];
      if (tab) {
        e.preventDefault();
        select(tab.id);
      }
    }
  }
</script>

<svelte:window on:keydown={handleKeydown} />

<div class="relative flex h-screen overflow-hidden bg-dark {frameless && !maximized ? 'window-card' : ''}">
  {#if !onCover}
    <Sidebar {tabs} active={activeTab.id} onSelect={select} {appVersion} {envInfo} {badges} />
  {/if}

  {#if frameless}
    <div class="absolute right-2 top-[5px] z-40"><WindowControls {maximized} /></div>
  {/if}

  <div class="flex-1 flex flex-col overflow-hidden min-w-0">
    {#if onCover}
      <div class="flex-1 min-h-0">
        <Cover
          {appVersion}
          onManager={() => select("edition")}
          onPrepare={() => select("prepare")}
          showOfficial={officialVisible}
          onOfficial={() => select("official")}
        />
      </div>
    {:else}
      <!-- The banner of the section stays where it is while the section scrolls under it. -->
      <PageHero title={activeTab.title} icon={activeTab.icon} />
      <div id="main-scroll" class="content-scroll flex-1 overflow-y-auto px-7 py-6">
        {#if activeTab.id === "official"}
          <Official detected={envInfo?.edition ?? ""} />
        {:else}
          <svelte:component this={ActiveView} />
        {/if}
      </div>
    {/if}

    <JobBar />

    <!-- The thin bar of the other Soplos apps, sliding while a job runs. -->
    <div class="h-1.5 bg-surface-2 overflow-hidden shrink-0 relative" class:invisible={!$isJobRunning}>
      {#if $isJobRunning && runningPercent !== null}
        <!-- A build says how far it is: the bar fills. -->
        <div class="absolute inset-y-0 left-0 bg-primary transition-[width] duration-500" style="width: {runningPercent}%"></div>
      {:else if $isJobRunning}
        <div class="h-full bg-primary progress-fill"></div>
      {/if}
    </div>
  </div>

  {#if aboutOpen}
    <AboutDialog onClose={() => (aboutOpen = false)} />
  {/if}
</div>
