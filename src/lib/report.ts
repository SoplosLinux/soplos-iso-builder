import { writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";

/** What the backend reads of this system (commands/inspect.rs). */
export interface Check {
  id: string;
  state: "ok" | "warn" | "fail";
  values: Record<string, string>;
}

/** A solution, worked out by the backend; the window only shows it and asks for it. */
export interface Fix {
  id: string;
  required: boolean;
  values: Record<string, string>;
  runnable: boolean;
  blocked: string | null;
  danger: boolean;
  commands: string[];
}

export interface FileInfo {
  size: number;
  modified: number;
}

export interface SystemReport {
  kernel: string;
  checks: Check[];
  /** How the builder solves what the checks found lacking (commands/fixes.rs). */
  fixes: Fix[];
  free: number | null;
  used: number | null;
  desktop: {
    user: string;
    skelEntries: { path: string; dir: boolean; size: number }[];
    skelTruncated: boolean;
    dconf: FileInfo | null;
  };
  initrd: {
    vmlinuz: boolean;
    initrdLink: boolean;
    firmware: { path: string; found: boolean }[];
    storageDrivers: string[];
    gpuDrivers: string[];
    inputDrivers: string[];
    treeInitrd: FileInfo | null;
    treeVmlinuz: FileInfo | null;
  };
  iso: {
    path: string;
    file: FileInfo | null;
    treeExists: boolean;
    staticPresent: number;
    staticTotal: number;
    squashfs: FileInfo | null;
  };
}

export const report = writable<SystemReport | null>(null);
export const reportFailed = writable(false);
export const reportLoading = writable(false);

/** Reads the system again for an edition. */
export async function loadReport(codename: string): Promise<void> {
  reportLoading.set(true);
  try {
    report.set(await invoke<SystemReport>("inspect_system", { codename }));
    reportFailed.set(false);
  } catch {
    report.set(null);
    reportFailed.set(true);
  } finally {
    reportLoading.set(false);
  }
}
