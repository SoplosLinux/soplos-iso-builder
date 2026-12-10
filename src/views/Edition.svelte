<script lang="ts">
  import { onMount } from "svelte";
  import { _ } from "svelte-i18n";
  import { api } from "../lib/api";
  import { editions, selectedEdition, editionsFailed, loadEditions, type EditionDetails } from "../lib/edition";
  import Modal from "../components/Modal.svelte";
  import ListBox from "../components/ListBox.svelte";
  import InfoList from "../components/InfoList.svelte";
  import Fold from "../components/Fold.svelte";
  import Select from "../components/Select.svelte";
  import Notice from "../components/Notice.svelte";
  import { Monitor, Plus } from "lucide-svelte";

  // The edition of this system, read as the other apps read it.
  let detected = "";

  // The names of the desktops are names of products: they are not translated.
  const DESKTOPS: Record<string, string> = { gnome: "GNOME", xfce: "Xfce", plasma: "Plasma" };

  onMount(async () => {
    try {
      detected = (await api.invoke<{ edition: string }>("get_environment_info")).edition;
    } catch {
      detected = "";
    }
    await loadEditions(detected, $selectedEdition);
  });

  $: current = $editions.find((e) => e.codename === $selectedEdition);

  // What anyone recognises of an edition.
  $: rows = current
    ? ([
        [$_("edition.name"), current.name],
        [$_("edition.version"), current.version],
        [$_("edition.isoFile"), current.isoFile],
        [$_("edition.desktop"), DESKTOPS[current.desktop.id] ?? current.desktop.id],
        [$_("edition.displayManager"), current.displayManager],
      ] as [string, string][])
    : [];

  // What the builder needs and few look at: kept closed.
  $: detailRows = current
    ? ([
        [$_("edition.codename"), current.codename],
        [$_("edition.volume"), current.iso.volumeId],
        [$_("edition.liveUser"), current.liveUser],
        [$_("edition.copyRules"), String(current.rsyncFilters.length)],
        [$_("edition.cleanupItems"), String(current.desktop.cleanupHome.length + current.desktop.cleanupRoot.length)],
      ] as [string, string][])
    : [];

  // The files that tell which edition the system is, one after the other.
  $: identityLines = (current?.identityFiles ?? []).flatMap((file) => [`── ${file.path} ──`, ...file.text.trimEnd().split("\n"), ""]).slice(0, -1);

  // --- A new edition -----------------------------------------------------------------

  // The session managers Soplos Linux Installer knows how to leave without the live
  // autologin (helper/system.rs: lightdm, gdm3; plasmalogin it enables). With any other
  // it does nothing, and the form says so.
  const KNOWN_SESSIONS = ["lightdm", "gdm3", "plasmalogin"];
  const ID = /^[a-z0-9][a-z0-9-]*$/;
  const SESSION = /^[A-Za-z0-9._-]+$/;
  const VERSION = /^[0-9A-Za-z.-]+$/;
  // The name goes inside quotes of GRUB and of its theme.
  const FORBIDDEN = /["\\$`{}\n\r]/;

  let formOpen = false;
  let name = "";
  let codename = "";
  let codenameTouched = false;
  let desktop = "";
  let desktopTouched = false;
  // The session managers installed in this system, and the one chosen.
  let sessions: string[] = KNOWN_SESSIONS;
  let sessionsFound = true;
  let session = "lightdm";
  let version = "";
  let formError = "";
  let saving = false;
  let notice: string | null = null;

  // "Soplos Linux Sway" -> "sway".
  function slug(text: string): string {
    return text
      .toLowerCase()
      .replace(/^soplos( linux)?\s+/, "")
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
  }

  // The codename and the desktop follow the name until they are written by hand.
  $: if (!codenameTouched) codename = slug(name);
  $: if (!desktopTouched) desktop = codename;

  $: valid =
    name.trim().length > 0 &&
    !FORBIDDEN.test(name) &&
    ID.test(codename) &&
    ID.test(desktop) &&
    VERSION.test(version) &&
    SESSION.test(session);

  $: unknownSession = !KNOWN_SESSIONS.includes(session);

  // What the system has installed is offered, not a fixed list; the one that starts at
  // boot is the first choice. If nothing is found the usual three are offered.
  async function loadSessions() {
    try {
      const found = await api.invoke<{ installed: string[]; active: string | null }>("list_display_managers");
      sessionsFound = found.installed.length > 0;
      sessions = sessionsFound ? found.installed : KNOWN_SESSIONS;
      session = found.active ?? sessions[0];
    } catch {
      sessionsFound = false;
      sessions = KNOWN_SESSIONS;
      session = KNOWN_SESSIONS[0];
    }
  }

  function openForm() {
    name = "";
    codename = "";
    codenameTouched = false;
    desktop = "";
    desktopTouched = false;
    version = current?.version ?? "2026.12";
    formError = "";
    formOpen = true;
    void loadSessions();
  }

  async function create() {
    if (!valid || saving) return;
    saving = true;
    formError = "";
    try {
      const made = await api.invoke<{ edition: EditionDetails; path: string }>("create_edition", {
        input: { name, codename, version, desktopId: desktop, displayManager: session },
      });
      await loadEditions(detected, made.edition.codename);
      notice = $_("edition.new.saved", { values: { path: made.path } });
      formOpen = false;
    } catch (error) {
      formError = String(error);
    } finally {
      saving = false;
    }
  }

  const field =
    "w-full bg-surface-2 border border-border rounded px-3 py-2 text-[0.85rem] text-text-bright outline-none focus-visible:ring-2 focus-visible:ring-primary/60";
</script>

{#if $editionsFailed}
  <p class="text-[0.9rem] text-danger">{$_("edition.loadError")}</p>
{:else}
  <div class="max-w-[820px] flex flex-col gap-5">
    <Notice bind:message={notice} />

    <div>
      <h3 class="text-[0.72rem] font-semibold tracking-[0.08em] uppercase text-text-muted/70 mb-2">{$_("edition.available")}</h3>
      <div class="flex flex-wrap gap-2.5">
        {#each $editions as edition}
          <button
            class="flex items-center gap-3 px-4 py-3 rounded border text-left transition-colors min-w-[190px]
              {edition.codename === $selectedEdition
              ? 'border-primary bg-primary/15 text-text-bright'
              : 'border-border bg-surface text-text hover:bg-surface-2 hover:text-text-bright'}"
            aria-pressed={edition.codename === $selectedEdition}
            on:click={() => selectedEdition.set(edition.codename)}
          >
            <Monitor size={20} class="shrink-0 {edition.codename === $selectedEdition ? 'text-primary' : 'text-text-muted'}" />
            <span class="flex flex-col min-w-0">
              <span class="font-semibold text-[0.9rem] truncate">{edition.name}</span>
              <span class="text-[0.72rem] text-text-muted">
                {DESKTOPS[edition.desktop.id] ?? edition.desktop.id}{edition.codename === detected ? ` · ${$_("edition.thisSystem")}` : ""}
              </span>
            </span>
          </button>
        {/each}
        <button
          class="flex items-center gap-3 px-4 py-3 rounded border border-dashed border-border text-text-muted hover:text-text-bright hover:border-primary transition-colors min-w-[150px]"
          on:click={openForm}
        >
          <Plus size={20} class="shrink-0" />
          <span class="font-semibold text-[0.9rem]">{$_("edition.new.button")}</span>
        </button>
      </div>
    </div>

    {#if current}
      <InfoList {rows} />

      <div class="flex flex-col gap-2">
        <ListBox title={$_("edition.identity.title")} lines={identityLines} max={190} />
        <p class="text-[0.78rem] text-text-muted leading-relaxed">
          {current.official ? $_("edition.identity.official") : $_("edition.identity.draft")}
        </p>
      </div>

      <Fold title={$_("edition.details")}>
        <InfoList rows={detailRows} />
        <p class="text-[0.78rem] text-text-muted leading-relaxed">{$_("edition.hint")}</p>
      </Fold>
    {/if}
  </div>
{/if}

{#if formOpen}
  <Modal
    variant="confirm"
    showIcon={false}
    maxWidth={520}
    title={$_("edition.new.title")}
    confirmLabel={$_("edition.new.create")}
    confirmDisabled={!valid || saving}
    onClose={() => (formOpen = false)}
    onConfirm={create}
  >
    <div class="flex flex-col gap-3">
      <label class="flex flex-col gap-1">
        <span class="text-[0.78rem] text-text-muted">{$_("edition.name")}</span>
        <input class={field} type="text" placeholder="Soplos Linux Sway" bind:value={name} />
      </label>
      <label class="flex flex-col gap-1">
        <span class="text-[0.78rem] text-text-muted">{$_("edition.codename")} · {$_("edition.new.codenameHint")}</span>
        <input class="{field} font-mono" type="text" bind:value={codename} on:input={() => (codenameTouched = true)} />
      </label>
      <label class="flex flex-col gap-1">
        <span class="text-[0.78rem] text-text-muted">{$_("edition.desktop")}</span>
        <input class="{field} font-mono" type="text" placeholder="sway" bind:value={desktop} on:input={() => (desktopTouched = true)} />
      </label>
      <div class="grid grid-cols-2 gap-3">
        <div class="flex flex-col gap-1 min-w-0" style="--fpy: 8px; --fs: 0.85rem">
          <span class="text-[0.78rem] text-text-muted">{$_("edition.displayManager")}</span>
          <Select value={session} options={sessions} label={$_("edition.displayManager")} on:change={(e) => (session = e.detail)} />
        </div>
        <label class="flex flex-col gap-1">
          <span class="text-[0.78rem] text-text-muted">{$_("edition.version")}</span>
          <input class="{field} font-mono" type="text" bind:value={version} />
        </label>
      </div>
      {#if !sessionsFound}
        <p class="text-[0.78rem] text-text-muted leading-relaxed">{$_("edition.new.sessionNone")}</p>
      {:else if unknownSession}
        <p class="text-[0.78rem] text-warning leading-relaxed">{$_("edition.new.sessionUnknown")}</p>
      {/if}
      {#if formError}
        <p class="text-[0.8rem] text-danger">{formError}</p>
      {/if}
    </div>
  </Modal>
{/if}
