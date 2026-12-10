import { writable, get } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface Job {
  id: number;
  title: string;
  lines: string[];
  status: "running" | "done" | "failed" | "cancelled";
  /** How far a build is, 0 to 100; null for a job that does not say it. */
  percent: number | null;
}

const MAX_LINES = 500;

export const jobs = writable<Job[]>([]);
export const isJobRunning = writable(false);

let initialized = false;

export async function cancelJob() {
  try {
    await invoke("cancel_current_job");
  } catch (err) {
    console.error("Error cancelling job:", err);
  }
}

export async function initJobs() {
  if (initialized) return;
  initialized = true;

  await listen<{ id: number; title: string }>("job-start", ({ payload }) => {
    isJobRunning.set(true);
    jobs.update((list) => [
      ...list.slice(-20),
      { id: payload.id, title: payload.title, lines: [], status: "running", percent: null },
    ]);
  });

  await listen<{ id: number; line: string }>("job-line", ({ payload }) => {
    jobs.update((list) =>
      list.map((j) => {
        if (j.id !== payload.id) return j;
        return {
          ...j,
          lines: [...j.lines, payload.line].slice(-MAX_LINES),
        };
      })
    );
  });

  await listen<{ id: number; percent: number }>("job-progress", ({ payload }) => {
    jobs.update((list) => list.map((j) => (j.id === payload.id ? { ...j, percent: payload.percent } : j)));
  });

  await listen<{ id: number; success: boolean; cancelled?: boolean }>("job-done", ({ payload }) => {
    jobs.update((list) =>
      list.map((j) => {
        if (j.id !== payload.id) return j;
        const status = payload.cancelled ? "cancelled" : payload.success ? "done" : "failed";
        return {
          ...j,
          status,
        };
      })
    );
    const hasRunning = get(jobs).some((j) => j.status === "running");
    isJobRunning.set(hasRunning);
  });
}

// A step the backend marks as translatable (STEP_MARK in commands/run.rs):
// the record separator, then {"k": key, "v": values}. Anything else is the
// raw output of a tool and is shown as it is.
const STEP_MARK = "\u001e";
type Translate = (key: string, options?: { values?: Record<string, string> }) => string;

export function jobText(raw: string, t: Translate): string {
  if (!raw.startsWith(STEP_MARK)) return raw;
  try {
    const step = JSON.parse(raw.slice(1)) as { k: string; v: Record<string, string> };
    // A solution of the system takes the title of its card.
    if (step.k === "fix") return t(`home.fix.${step.v.id}.title`, { values: step.v });
    return t(`jobs.steps.${step.k}`, { values: step.v });
  } catch {
    return raw.slice(1);
  }
}

/** The key of a translatable line (the title of a job is one), or "". */
export function jobKey(raw: string): string {
  if (!raw.startsWith(STEP_MARK)) return "";
  try {
    return (JSON.parse(raw.slice(1)) as { k: string }).k;
  } catch {
    return "";
  }
}

/** The step of the build a job reached: the key of the last step line it printed, or "". */
export function lastStep(lines: string[]): string {
  for (let i = lines.length - 1; i >= 0; i--) {
    if (!lines[i].startsWith(STEP_MARK)) continue;
    try {
      return (JSON.parse(lines[i].slice(1)) as { k: string }).k;
    } catch {
      // A broken line is skipped: the one before it still tells where the job was.
    }
  }
  return "";
}

/**
 * The stages the user sees, and the steps of the helper (helper/steps.rs) each
 * one holds. Eight steps are too many to follow; four are not.
 */
export const STAGES = [
  { id: "prepare", steps: ["tree", "skel", "initrd"] },
  { id: "copy", steps: ["copy", "cleanup"] },
  { id: "compress", steps: ["squashfs"] },
  { id: "iso", steps: ["iso", "finish"] },
] as const;

export type StageState = "idle" | "running" | "done" | "failed" | "cancelled";

/** The state of each stage, from the last job: all idle while there is none. */
export function stageStates(job: Job | undefined): StageState[] {
  if (!job) return STAGES.map(() => "idle");
  if (job.status === "done") return STAGES.map(() => "done");
  const step = lastStep(job.lines);
  const at = STAGES.findIndex((s) => (s.steps as readonly string[]).includes(step));
  const here: StageState = job.status === "running" ? "running" : job.status;
  return STAGES.map((_, i) => (at < 0 ? (i === 0 ? here : "idle") : i < at ? "done" : i === at ? here : "idle"));
}
