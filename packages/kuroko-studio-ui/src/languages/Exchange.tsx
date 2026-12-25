import type { JSX } from "nsh";

import { pickExchanged, pickPlace } from "../files";
import type { Taken } from "../native/types";
import type { Studio } from "../studio";
import { MoreButton, say } from "../ui";
import { t, tn } from "../words";
import { languageOf, offer } from "./tongues";

/** Giving the texts of the language that is open to others, and taking them back. */
export function Exchange(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  // It stays while the writer turns from one language to the next. What was begun with one ends with it.
  const tag = () => studio.tongue().tag;
  const language = () => languageOf(studio, tag());
  const write = async (tag: string, format: "csv" | "po") => {
    const to = await pickPlace(t("Where to write the texts"), `${tag}.${format}`);
    if (to === null) return;
    const done = studio.takeIn<null | undefined>(t("The texts were not written"), (project) => project.exportTexts(tag, to));
    if (done !== null) say({ kind: "done", title: t("The texts are written"), detail: to });
  };
  const read = async (tag: string) => {
    const from = await pickExchanged();
    if (from !== null) takeTexts(studio, tag, from);
  };
  return (
    <MoreButton
      label={t("What to do with these texts")}
      commands={[
        { label: t("Write a table for a spreadsheet…"), icon: "export", run: () => void write(tag(), "csv") },
        { label: t("Write a PO file for translators…"), icon: "export", run: () => void write(tag(), "po") },
        { label: t("Take in what came back…"), icon: "enter", run: () => void read(tag()) },
        null,
        {
          label: t("Players can choose %{name}", { name: language()?.name ?? tag() }),
          checked: language()?.offered,
          run: () => offer(studio, tag(), !language()?.offered),
        },
      ]}
    />
  );
}

/** Takes in a table or a PO file, and says what it was worth. */
export function takeTexts(studio: Studio, tag: string, from: string): void {
  const taken = studio.takeIn<Taken>(t("The translation was not taken in"), (project) => project.importTexts(tag, from));
  if (taken === null) return;
  const { changed, problems = [], outdated = [], unknown = [] } = taken;
  const details = [
    problems.length > 0 && tn(problems.length, "One text leaves something out or is written wrong.", "%{count} texts leave something out or are written wrong."),
    outdated.length > 0 && tn(outdated.length, "One was made from words the script no longer has.", "%{count} were made from words the script no longer has."),
    unknown.length > 0 && tn(unknown.length, "One belongs to no text of the game.", "%{count} belong to no text of the game."),
  ].filter(Boolean);
  say({
    kind: "done",
    title: changed === 0 ? t("Nothing new was in it") : tn(changed, "One translation is new", "%{count} translations are new"),
    detail: details.length > 0 ? details.join(" ") : undefined,
  });
}
