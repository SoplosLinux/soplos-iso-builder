<script lang="ts">
  import { getContext } from "svelte";
  import { _ } from "svelte-i18n";
  import { CheckCircle, AlertTriangle, XCircle, Info, RefreshCw, Hammer, Lightbulb, Wrench } from "lucide-svelte";
  import CommandBox from "../components/CommandBox.svelte";
  import Fold from "../components/Fold.svelte";
  import Modal from "../components/Modal.svelte";
  import { api } from "../lib/api";
  import { isJobRunning } from "../lib/jobs";
  import { report, reportFailed, reportLoading, loadReport, type Fix } from "../lib/report";
  import { editions, selectedEdition } from "../lib/edition";
  import { formatBytes } from "../lib/format";

  const navigate = getContext<(id: string) => void>("navigate");

  // What the builder makes by itself is not a warning: it only says so.
  const BY_ITSELF = ["tree", "workDir"];
  const ICONS = { ok: CheckCircle, warn: AlertTriangle, fail: XCircle };
  const COLORS = { ok: "text-success", warn: "text-warning", fail: "text-danger" };

  $: current = $editions.find((e) => e.codename === $selectedEdition);
  $: checks = $report?.checks ?? [];
  $: fixes = $report?.fixes ?? [];
  $: todo = fixes.filter((f) => f.required);
  $: advice = fixes.filter((f) => !f.required);

  // The sizes come as bytes: they are written the way people read them.
  function readable(raw: Record<string, string>): Record<string, string> {
    const out = { ...raw };
    for (const key of ["free", "used"]) if (key in out) out[key] = formatBytes(out[key]);
    return out;
  }

  let shownCommands: Record<string, boolean> = {};
  let asking: Fix | null = null;
  let failed: Record<string, string> = {};

  async function apply(fix: Fix) {
    asking = null;
    failed = { ...failed, [fix.id]: "" };
    try {
      await api.invoke("apply_fix", { codename: $selectedEdition, id: fix.id });
    } catch (error) {
      failed = { ...failed, [fix.id]: String(error) };
    }
  }
</script>

<div class="flex flex-col gap-5 max-w-[820px]">
  {#if $reportFailed}
    <p class="text-[0.9rem] text-text-bright">{$_("report.failed")}</p>
  {:else if $report}
    <div class="flex flex-wrap items-center gap-4 rounded border border-border bg-surface px-5 py-4">
      <svelte:component this={todo.length ? AlertTriangle : CheckCircle} size={26} class="shrink-0 {todo.length ? 'text-warning' : 'text-success'}" />
      <div class="flex-1 min-w-[220px]">
        <p class="text-[1rem] font-semibold text-text-bright">{todo.length ? $_("home.status.todo") : $_("home.status.ready")}</p>
        {#if current}
          <p class="text-[0.8rem] text-text-muted mt-0.5">
            {current.name} {current.version}
            <button class="text-primary hover:underline ml-1" on:click={() => navigate("edition")}>{$_("home.change")}</button>
          </p>
        {/if}
      </div>
      <button
        class="flex items-center gap-2 px-5 py-2 rounded bg-primary hover:bg-primary-hover text-text-bright font-semibold text-[0.88rem] disabled:opacity-40 disabled:cursor-not-allowed"
        disabled={!current}
        on:click={() => navigate("build")}
      >
        <Hammer size={16} />
        {$_("home.goBuild")}
      </button>
    </div>

    {#each [todo, advice] as group, g}
      {#if group.length}
        <div class="flex flex-col gap-3">
          <h3 class="flex items-center gap-1.5 text-[0.72rem] font-semibold tracking-[0.08em] uppercase text-text-muted/70">
            {#if g === 1}<Lightbulb size={13} />{/if}
            {g === 0 ? $_("home.todo") : $_("home.advice")}
          </h3>
          {#each group as fix (fix.id)}
            <div class="flex flex-col gap-2.5 rounded border border-border bg-surface px-5 py-4">
              <div class="flex flex-wrap items-start gap-4">
                <div class="flex-1 min-w-[240px]">
                  <p class="text-[0.92rem] font-semibold text-text-bright">{$_(`home.fix.${fix.id}.title`, { values: readable(fix.values) })}</p>
                  <p class="text-[0.84rem] text-text leading-relaxed mt-1">{$_(`home.fix.${fix.id}.text`, { values: readable(fix.values) })}</p>
                  {#if fix.blocked}
                    <p class="text-[0.82rem] text-warning mt-1.5">{$_(`home.fix.blocked.${fix.blocked}`, { values: fix.values })}</p>
                  {/if}
                </div>
                {#if fix.runnable && !fix.blocked}
                  <button
                    class="flex items-center gap-2 px-4 py-2 rounded font-semibold text-[0.85rem] shrink-0 disabled:opacity-40 disabled:cursor-not-allowed
                      {fix.danger ? 'bg-danger hover:bg-danger/85 text-text-bright' : 'bg-primary hover:bg-primary-hover text-text-bright'}"
                    disabled={$isJobRunning}
                    on:click={() => (asking = fix)}
                  >
                    <Wrench size={15} />
                    {$_("home.fix.do")}
                  </button>
                {/if}
              </div>
              {#if failed[fix.id]}
                <p class="text-[0.8rem] text-danger">{failed[fix.id]}</p>
              {/if}
              {#if fix.commands.length}
                <div>
                  <button class="text-[0.76rem] text-text-muted hover:text-text-bright hover:underline" on:click={() => (shownCommands = { ...shownCommands, [fix.id]: !shownCommands[fix.id] })}>
                    {shownCommands[fix.id] ? $_("home.fix.hideCommand") : $_("home.fix.showCommand")}
                  </button>
                  {#if shownCommands[fix.id]}
                    <div class="mt-2"><CommandBox lines={fix.commands} /></div>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {/each}

    <Fold title={$_("home.allChecks")}>
      <ul class="flex flex-col divide-y divide-border">
        {#each checks as check}
          {@const quiet = check.state === "warn" && BY_ITSELF.includes(check.id)}
          <li class="flex items-center gap-3 py-2 text-[0.82rem]">
            <svelte:component this={quiet ? Info : ICONS[check.state]} size={16} class="shrink-0 {quiet ? 'text-text-muted' : COLORS[check.state]}" />
            <span class="text-text">{$_(`report.check.${check.id}.${check.state}`, { values: readable(check.values) })}</span>
          </li>
        {/each}
      </ul>
    </Fold>
  {/if}

  <div>
    <button
      class="flex items-center gap-2 px-4 py-2 rounded border border-border text-text hover:bg-surface-2 text-[0.85rem] disabled:opacity-40 disabled:cursor-not-allowed"
      disabled={$reportLoading || !$selectedEdition}
      on:click={() => loadReport($selectedEdition)}
    >
      <RefreshCw size={15} />
      {$_("report.checkAgain")}
    </button>
  </div>
</div>

{#if asking}
  {@const fix = asking}
  <Modal
    variant={fix.danger ? "danger" : "confirm"}
    title={$_(`home.fix.${fix.id}.title`, { values: readable(fix.values) })}
    confirmLabel={$_("home.fix.do")}
    maxWidth={560}
    onClose={() => (asking = null)}
    onConfirm={() => apply(fix)}
  >
    <div class="flex flex-col gap-3">
      <p class="text-[0.85rem] text-text leading-relaxed">
        {fix.danger ? $_("home.fix.confirmDanger", { values: fix.values }) : $_("home.fix.confirm")}
      </p>
      <CommandBox lines={fix.commands} />
    </div>
  </Modal>
{/if}
