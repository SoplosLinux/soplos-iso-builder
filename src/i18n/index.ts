import { register, init, getLocaleFromNavigator, locale as currentLocale } from "svelte-i18n";
import { invoke } from "@tauri-apps/api/core";

export const SUPPORTED_LOCALES = ["en", "es", "de", "fr", "it", "pt", "ro", "ru"] as const;
export type SupportedLocale = (typeof SUPPORTED_LOCALES)[number];

export const LOCALE_NAMES: Record<SupportedLocale, string> = {
  en: "English",
  es: "Español",
  de: "Deutsch",
  fr: "Français",
  it: "Italiano",
  pt: "Português",
  ro: "Română",
  ru: "Русский",
};

register("en", () => import("./locales/en.json"));
register("es", () => import("./locales/es.json"));
register("de", () => import("./locales/de.json"));
register("fr", () => import("./locales/fr.json"));
register("it", () => import("./locales/it.json"));
register("pt", () => import("./locales/pt.json"));
register("ro", () => import("./locales/ro.json"));
register("ru", () => import("./locales/ru.json"));

const STORAGE_KEY = "soplos-iso-builder-locale";

function isSupported(locale: string | null | undefined): locale is SupportedLocale {
  return !!locale && (SUPPORTED_LOCALES as readonly string[]).includes(locale);
}

// A manual pick from the language switcher always wins. Without one, the language of the
// session, read by the backend from LANGUAGE, LC_ALL, LC_MESSAGES and LANG (WebKitGTK does
// not always report it), then the one of WebKit, then English.
async function initialLocale(): Promise<SupportedLocale> {
  const stored = localStorage.getItem(STORAGE_KEY);
  if (isSupported(stored)) return stored;

  try {
    const system = await invoke<string>("get_system_language");
    if (isSupported(system)) return system;
  } catch {
    // Not in the app (a plain browser while developing): WebKit decides.
  }

  const fromNavigator = getLocaleFromNavigator();
  const base = fromNavigator?.split("-")[0];
  if (isSupported(base)) return base;

  return "en";
}

export function setLocale(locale: SupportedLocale) {
  localStorage.setItem(STORAGE_KEY, locale);
  currentLocale.set(locale);
}

// init()'s return type is `void | Promise<void>` (it's synchronous only
// when every registered locale is already loaded, which never applies here
// since each one is a dynamic import) — wrapped so main.ts always gets a
// real Promise to wait on.
export const i18nReady = initialLocale().then((first) =>
  init({
    fallbackLocale: "en",
    initialLocale: first,
  }),
);
