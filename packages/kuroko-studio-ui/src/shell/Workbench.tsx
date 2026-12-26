import { computed, type JSX, signal, View, windowSize } from "nsh";
import { follow } from "kuroko-player-ui";

import { arrangement, drawerOpen } from "../arrangement";
import { Languages } from "../languages/Languages";
import { Review } from "../languages/Review";
import { Reviewing } from "../languages/reviewing";
import { reviewed } from "../languages/tongues";
import { Auditioned } from "../library/Auditioned";
import { Pictures } from "../library/Pictures";
import { Sounds } from "../library/Sounds";
import { Arranging } from "../look/arranging";
import { Look } from "../look/Look";
import { ScreensPreview } from "../look/Screens";
import { TitlePreview } from "../look/TitleScreen";
import { Script } from "../script/Script";
import type { Pane as PaneName } from "../settings";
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
import { RecordList } from "../world/RecordList";
import { RecordPage } from "../world/RecordPage";
import { VariableList } from "../world/VariableList";
import { Drawer } from "./Drawer";
import { Kept } from "./Kept";
import { least, Pane, Panes, squeezed } from "./Panes";
import { CAST_MIN, DROP_MIN } from "./room";

/** The parts of the Bible with a list of their own beside the page. */
const LISTED: readonly Section[] = ["cast", "notes", "records"];
/** What the form below the stage keeps of the pane: that of the caret, and that of a text, which has to be read in full. */
const [DETAILS, TEXT] = [200, 260];

/**
 * Where a game is made: the script, the Bible and the look, each with what stands beside it. They share one stage, which
 * stays as it is while the writer goes from one to the next.
 */
export function Workbench(props: { studio: Studio; rehearsal: Rehearsal; playtest: Playtest }): JSX.Element {
  const { studio, rehearsal, playtest } = props;
  const arranging = new Arranging(studio);
  const reviewing = new Reviewing(studio, rehearsal);
  const { full } = rehearsal;
  const bible = () => studio.view() === "bible";
  const look = () => studio.view() === "look";
  const at = (section: Section) => bible() && studio.section() === section;
  /** A page of the Bible steps aside for the script while something is dragged out of it. */
  const page = (section: Section, children: () => JSX.Element) => (
    <Kept shown={at(section) && !studio.scripting()} aside={at(section)}>{children}</Kept>
  );
  const previewed = () => look() && !studio.staged();
  // What is listened to goes silent with the page, the part of the look or the list it was heard out of.
  const listening = () => [studio.view(), bible() ? studio.section() : look() ? studio.lookPart() : "", drawerOpen(studio) && studio.drawer(), full()].join();
  follow(listening, () => studio.listener.stop());
  const drawer = () => drawerOpen(studio) && !full();
  /** Write has the stage first, and the page beside it. */
  const theater = () => studio.view() === "write" && arrangement(studio) === "rehearsal";
  /** What is gone through in a language has its form below the stage, which is there with or without it. */
  const reviews = () => reviewed(studio) !== null && !studio.scripting();
  const pageName = (): PaneName => (look() ? "controls" : theater() ? "script" : reviews() ? "queue" : "page");
  const stageName = (): PaneName => (theater() ? "theater" : reviews() ? "review" : "stage");
  const listed = () => bible() && LISTED.includes(studio.section()) && !full();
  const staged = () => studio.staged() || previewed() || reviews();
  const pageMin = () => (at("cast") && !studio.scripting() ? CAST_MIN : undefined);
  /** How high the panes are. */
  const high = signal(0);
  const stageMin = () => (bible() && studio.scripting() ? DROP_MIN : undefined);
  /** The panes that keep their size, where the window is too small for all that the writer gave them. */
  const most = computed(() => {
    const fixed: PaneName[] = [
      ...(drawer() ? (["drawer"] as const) : []),
      ...(bible() ? (["parts"] as const) : []),
      ...(listed() ? (["list"] as const) : []),
      ...(look() ? (["controls"] as const) : []),
    ];
    const others = [look() ? 0 : (pageMin() ?? least([pageName()])), staged() ? (stageMin() ?? least([stageName()])) : 0];
    return squeezed(fixed, windowSize().width - others.reduce((sum, size) => sum + size, 0));
  });
  return (
    <View class="flex-1">
      <Panes label={t("Resize the panes")}>
        <Pane name="drawer" fixed most={most().drawer} visible={drawer()}>
          <Kept shown={drawerOpen(studio)}>
            {() => <Drawer studio={studio} rehearsal={rehearsal} playtest={playtest} />}
          </Kept>
        </Pane>
        <Pane name="parts" fixed most={most().parts} visible={bible() && !full()}>
          <Kept shown={bible()}>{() => <BibleParts studio={studio} />}</Kept>
        </Pane>
        <Pane name="list" fixed most={most().list} visible={listed()}>
          <Kept shown={at("cast")}>{() => <CastList studio={studio} />}</Kept>
          <Kept shown={at("notes")}>{() => <NoteList studio={studio} />}</Kept>
          <Kept shown={at("records")}>{() => <RecordList studio={studio} />}</Kept>
        </Pane>
        <Pane name={pageName()} fixed={look()} most={look() ? most().controls : undefined} least={pageMin()} visible={!full()}>
          <Kept shown={studio.scripting()}>{() => <Script studio={studio} rehearsal={rehearsal} />}</Kept>
          {page("cast", () => <CastPage studio={studio} />)}
          {page("notes", () => <NotesPage studio={studio} />)}
          {page("records", () => <RecordPage studio={studio} />)}
          {page("pictures", () => <Pictures studio={studio} />)}
          {page("sound", () => <Sounds studio={studio} />)}
          {page("variables", () => <VariableList studio={studio} rehearsal={rehearsal} playtest={playtest} />)}
          {page("languages", () => <Languages studio={studio} rehearsal={rehearsal} reviewing={reviewing} />)}
          <Kept shown={look()}>{() => <Look studio={studio} rehearsal={rehearsal} arranging={arranging} />}</Kept>
        </Pane>
        <Pane name={stageName()} least={stageMin()} visible={staged()}>
          <View class="absolute inset-0" style={{ pointerEvents: "none" }} onLayout={({ bounds }) => high.set(bounds.size.height)} />
          <Kept shown={!previewed()}>
            {() => (
              <>
                <Kept shown={studio.staged()} fits={!full() && (studio.view() === "write" || reviews())}>
                  {() => (
                    <Stage
                      rehearsal={rehearsal}
                      high={high()}
                      below={full() ? 0 : reviews() ? TEXT : studio.view() === "write" ? DETAILS : 0}
                      led={reviewing.staged()}
                    />
                  )}
                </Kept>
                <Kept shown={studio.view() === "write" && !full()}>{() => <Inspector studio={studio} rehearsal={rehearsal} />}</Kept>
                <Kept shown={reviews() && !full()}>{() => <Review studio={studio} reviewing={reviewing} />}</Kept>
              </>
            )}
          </Kept>
          <Kept shown={previewed() && studio.lookPart() === "title"}>{() => <TitlePreview studio={studio} rehearsal={rehearsal} />}</Kept>
          <If when={previewed() && studio.lookPart() === "screens"}>
            <ScreensPreview studio={studio} arranging={arranging} />
          </If>
        </Pane>
      </Panes>
      <Auditioned studio={studio} />
    </View>
  );
}
