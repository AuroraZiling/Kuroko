import { t } from "nsh/i18n";

import type { Json } from "../runtime/protocol";

/** A script value as the player reads it. */
export function display(value: Json): string {
  if (typeof value === "boolean") return value ? t("story.yes") : t("story.no");
  if (Array.isArray(value)) return value.length === 0 ? "–" : value.map(display).join(", ");
  if (typeof value === "number") return Number.isInteger(value) ? String(value) : value.toFixed(2).replace(/0$/, "");
  return value === null || value === "" ? "–" : String(value);
}
