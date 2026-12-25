// Taking recordings into the game, and writing what is to be read.

import { pickFolder } from "../files";
import type { Takes } from "../native/types";
import type { Studio } from "../studio";
import { complain, say } from "../ui";
import { listed } from "../wording";
import { t, tn } from "../words";

/** Files, or a folder of them. Each finds its line by its name, or is the one of `key`. */
export function takeVoices(studio: Studio, language: string | null, from: readonly string[], key: string | null = null): void {
  const takes = studio.takeIn<Takes>(t("The recordings were not taken in"), (project) => project.importVoices(language, [...from], key));
  if (takes !== null) report(takes);
}

/** Asks for a folder with recordings. */
export async function pickVoices(studio: Studio, language: string | null): Promise<void> {
  const from = await pickFolder(t("Where the recordings are"), t("Take them in"));
  if (from !== null) takeVoices(studio, language, [from]);
}

/** Writes what somebody is to read, or everybody; only what is not recorded yet where that is what is looked at. */
export async function writeVoices(studio: Studio, language: string | null, missing: boolean): Promise<void> {
  const to = await pickFolder(t("Where to write what is to be read"), t("Write it here"));
  if (to === null) return;
  try {
    const files = studio.project.writeVoices(language, to, null, missing);
    say({
      kind: "done",
      title: files === 0 ? t("There is nothing to record") : tn(files, "One file is written", "%{count} files are written"),
      detail: files === 0 ? undefined : to,
    });
  } catch (error) {
    complain(t("Nothing was written"), error);
  }
}

/** Says what taking recordings in did. */
function report(takes: Takes): void {
  const count = Object.keys(takes.taken).length;
  const { unknown = [], earlier = [] } = takes;
  const details = [
    unknown.length > 0 && t("No line is called %{names}.", { names: listed(unknown.slice(0, 4)) + (unknown.length > 4 ? "…" : "") }),
    earlier.length > 0 && tn(earlier.length, "One earlier take was left out.", "%{count} earlier takes were left out."),
    takes.turned_on && t("From now on lines find their voices by themselves."),
  ].filter(Boolean);
  say({
    kind: "done",
    title: count === 0 ? t("No recording was taken in") : tn(count, "One recording is in the game", "%{count} recordings are in the game"),
    detail: details.length > 0 ? details.join(" ") : undefined,
  });
}
