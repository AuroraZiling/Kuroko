import { type JSX, signal, View } from "nsh";

import { LanguageList } from "../languages/LanguageList";
import { Languages } from "../languages/Languages";
import { Look } from "../look/Look";
import { Pictures } from "../library/Pictures";
import { Sounds } from "../library/Sounds";
import { Outline } from "../script/Outline";
import { Script } from "../script/Script";
import { settings } from "../settings";
import { Inspector } from "../stage/Inspector";
import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import { Stage } from "../stage/Stage";
import type { Section, Studio } from "../studio";
import { t } from "../words";
import { CastList } from "../world/CastList";
import { NoteList } from "../world/NoteList";
import { CastPage, NotesPage } from "../world/Pages";
import { VariableList } from "../world/VariableList";
import { listed } from "./lists";
import { Pane, Panes } from "./Panes";

/** Where a game is written: the list of what the rail leads to, its page, and the stage, which stays beside every page. */
export function Write(props: { studio: Studio; rehearsal: Rehearsal; playtest: Playtest }): JSX.Element {
  const { studio, rehearsal, playtest } = props;
  const at = (section: Section) => studio.section() === section;
  return (
    <Panes label={t("Resize the panes")}>
      <Pane name="list" fixed visible={listed(studio.section())}>
        <Kept shown={at("scenes")}>{() => <Outline studio={studio} />}</Kept>
        <Kept shown={at("cast")}>{() => <CastList studio={studio} />}</Kept>
        <Kept shown={at("pictures")}>{() => <Pictures studio={studio} />}</Kept>
        <Kept shown={at("sound")}>{() => <Sounds studio={studio} />}</Kept>
        <Kept shown={at("notes")}>{() => <NoteList studio={studio} />}</Kept>
        <Kept shown={at("variables")}>{() => <VariableList studio={studio} rehearsal={rehearsal} playtest={playtest} />}</Kept>
        <Kept shown={at("languages")}>{() => <LanguageList studio={studio} />}</Kept>
      </Pane>
      <Pane name="page">
        <Kept shown={studio.withScript()}>{() => <Script studio={studio} />}</Kept>
        <Kept shown={at("cast") && !studio.withScript()} aside={at("cast") && studio.carded()}>
          {() => <CastPage studio={studio} />}
        </Kept>
        <Kept shown={at("notes")}>{() => <NotesPage studio={studio} />}</Kept>
        <Kept shown={at("look")}>{() => <Look studio={studio} rehearsal={rehearsal} />}</Kept>
        <Kept shown={at("languages")}>{() => <Languages studio={studio} rehearsal={rehearsal} />}</Kept>
      </Pane>
      <Pane name="stage" visible={settings().stage}>
        <Stage rehearsal={rehearsal} />
        <Kept shown={studio.scripting()}>{() => <Inspector studio={studio} />}</Kept>
      </Pane>
    </Panes>
  );
}

export interface KeptProps {
  shown: boolean;
  /** While it is not shown, it only steps aside: what is dragged out of it goes on being dragged. */
  aside?: boolean;
  children: () => JSX.Element;
}

/** Keeps what was looked at as it was left. */
export function Kept(props: KeptProps): JSX.Element {
  const seen = signal(false);
  const look = () => (props.shown ? "flex-1" : props.aside ? "pointer-events-none absolute inset-0 opacity-0" : "hidden");
  return (
    <If when={props.shown || seen()}>
      {() => {
        queueMicrotask(() => seen.set(true));
        return <View class={look()}>{props.children()}</View>;
      }}
    </If>
  );
}
