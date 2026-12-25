import { effect, type JSX } from "nsh";

import { LanguageList } from "../languages/LanguageList";
import { Languages } from "../languages/Languages";
import { Pictures } from "../library/Pictures";
import { Sounds } from "../library/Sounds";
import { Arranging } from "../look/arranging";
import { Look } from "../look/Look";
import { ScreensPreview } from "../look/Screens";
import { TitlePreview } from "../look/TitleScreen";
import { Script } from "../script/Script";
import { settings } from "../settings";
import { Inspector } from "../stage/Inspector";
import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import { Stage } from "../stage/Stage";
import type { Section, Studio } from "../studio";
import { t } from "../words";
import { BibleParts } from "../world/BibleParts";
import { CastList } from "../world/CastList";
import { NoteList } from "../world/NoteList";
import { CastPage, NotesPage } from "../world/Pages";
import { VariableList } from "../world/VariableList";
import { Drawer } from "./Drawer";
import { Kept } from "./Kept";
import { Pane, Panes } from "./Panes";

/** The parts of the Bible with a list of their own beside the page. */
const LISTED: readonly Section[] = ["cast", "notes", "languages"];

/**
 * Where a game is made: the script, the Bible and the look, each with what stands beside it. They share one stage, which
 * stays as it is while the writer goes from one to the next.
 */
export function Workbench(props: { studio: Studio; rehearsal: Rehearsal; playtest: Playtest }): JSX.Element {
  const { studio, rehearsal, playtest } = props;
  const arranging = new Arranging(studio);
  const { full } = rehearsal;
  const bible = () => studio.view() === "bible";
  const look = () => studio.view() === "look";
  const at = (section: Section) => bible() && studio.section() === section;
  /** A page of the Bible steps aside for the script while something is dragged out of it. */
  const page = (section: Section, children: () => JSX.Element) => (
    <Kept shown={at(section) && !studio.scripting()} aside={at(section)}>{children}</Kept>
  );
  const previewed = () => look() && !studio.staged();
  // What is listened to in the lists goes silent with them.
  const listening = () => at("sound") || at("languages") || look() || (studio.view() === "write" && settings().drawer && studio.drawer() === "assets");
  effect(() => {
    if (!listening()) studio.listener.stop();
  });
  return (
    <Panes label={t("Resize the panes")}>
      <Pane name="drawer" fixed visible={studio.view() === "write" && settings().drawer && !full()}>
        <Kept shown={studio.view() === "write" && settings().drawer}>
          {() => <Drawer studio={studio} rehearsal={rehearsal} playtest={playtest} />}
        </Kept>
      </Pane>
      <Pane name="parts" fixed visible={bible() && !full()}>
        <Kept shown={bible()}>{() => <BibleParts studio={studio} />}</Kept>
      </Pane>
      <Pane name="list" fixed visible={bible() && LISTED.includes(studio.section()) && !full()}>
        <Kept shown={at("cast")}>{() => <CastList studio={studio} />}</Kept>
        <Kept shown={at("notes")}>{() => <NoteList studio={studio} />}</Kept>
        <Kept shown={at("languages")}>{() => <LanguageList studio={studio} />}</Kept>
      </Pane>
      <Pane name={look() ? "controls" : "page"} fixed={look()} visible={!full()}>
        <Kept shown={studio.scripting()}>{() => <Script studio={studio} />}</Kept>
        {page("cast", () => <CastPage studio={studio} />)}
        {page("notes", () => <NotesPage studio={studio} />)}
        {page("pictures", () => <Pictures studio={studio} />)}
        {page("sound", () => <Sounds studio={studio} />)}
        {page("variables", () => <VariableList studio={studio} rehearsal={rehearsal} playtest={playtest} />)}
        {page("languages", () => <Languages studio={studio} rehearsal={rehearsal} />)}
        <Kept shown={look()}>{() => <Look studio={studio} rehearsal={rehearsal} arranging={arranging} />}</Kept>
      </Pane>
      <Pane name="stage" visible={studio.staged() || previewed()}>
        <Kept shown={!previewed()}>
          {() => (
            <>
              <Stage rehearsal={rehearsal} alone={studio.view() !== "write" || full()} />
              <Kept shown={studio.view() === "write" && !full()}>{() => <Inspector studio={studio} rehearsal={rehearsal} />}</Kept>
            </>
          )}
        </Kept>
        <Kept shown={previewed() && studio.lookPart() === "title"}>{() => <TitlePreview studio={studio} rehearsal={rehearsal} />}</Kept>
        <If when={previewed() && studio.lookPart() === "screens"}>
          <ScreensPreview studio={studio} arranging={arranging} />
        </If>
      </Pane>
    </Panes>
  );
}
