/** A size in bytes as people read it: "12.3 GiB". */
export function formatBytes(value: number | string): string {
  const bytes = Number(value);
  if (!Number.isFinite(bytes)) return "";
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let size = bytes;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit++;
  }
  return `${unit === 0 ? size : size.toFixed(1)} ${units[unit]}`;
}

/** A moment, in seconds since 1970, in the format of the language of the window. */
export function formatDate(seconds: number, locale?: string): string {
  return new Date(seconds * 1000).toLocaleString(locale);
}
