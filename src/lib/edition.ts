import { writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";

/** An edition as the backend gives it (commands/editions.rs). */
export interface EditionDetails {
  codename: string;
  name: string;
  version: string;
  iso: { fileName: string; volumeId: string; hostname: string };
  liveUser: string;
  displayManager: string;
  tree: { diskInfo: string; welcomeText: string; releaseLabel: string; releaseDescription: string };
  desktop: {
    id: string;
    skelExport: string;
    injectIntoLiveUser: string[];
    extraExcludes: string[];
    cleanupHome: string[];
    cleanupRoot: string[];
  };
  /** The name of the ISO file with the default version. */
  isoFile: string;
  /** Every rule of rsync for the copy, in the order they are given. */
  rsyncFilters: string[];
  /** The files that tell which edition the system is, as they would be written. */
  identityFiles: { path: string; text: string }[];
  /** One of the family: its identity files come in a package of its repository. */
  official: boolean;
}

/** Every edition the builder knows. */
export const editions = writable<EditionDetails[]>([]);

/** The codename of the edition chosen, "" until the list is read. */
export const selectedEdition = writable<string>("");

/** True when the editions could not be read. */
export const editionsFailed = writable(false);

/**
 * Reads the editions. The one chosen stays if it is still there; otherwise the
 * edition of this system, when it is one of them, or the first.
 */
export async function loadEditions(detected: string, current: string): Promise<void> {
  try {
    const list = await invoke<EditionDetails[]>("list_editions");
    editions.set(list);
    editionsFailed.set(false);
    const names = list.map((e) => e.codename);
    selectedEdition.set(names.includes(current) ? current : names.includes(detected) ? detected : (names[0] ?? ""));
  } catch {
    editions.set([]);
    editionsFailed.set(true);
    selectedEdition.set("");
  }
}
