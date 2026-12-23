import { type JSX, signal, View } from "nsh";

import { Look } from "../look/Look";
import { Pictures, Sounds } from "../script/Assets";
import { Outline } from "../script/Outline";
import { Script } from "../script/Script";
import { settings } from "../settings";
import { Inspector } from "../stage/Inspector";
import type { Rehearsal } from "../stage/rehearsal";
import { Stage } from "../stage/Stage";
import type { Section, Studio } from "../studio";
import { CastList, NoteList } from "../world/Lists";
import { CastPage, NotesPage } from "../world/Pages";
import { Variables } from "../world/Variables";
import { listed } from "./lists";
import { Pane, Panes } from "./Panes";

/** Where a game is written: the list of what the rail leads to, its page, and the stage, which stays beside every page. */
export function Write(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const at = (section: Section) => studio.section() === section;
  return (
    <Panes label="Resize the panes">
      <Pane name="list" fixed visible={listed(studio.section())}>
        <Kept shown={at("scenes")}>{() => <Outline studio={studio} />}</Kept>
        <Kept shown={at("cast")}>{() => <CastList studio={studio} />}</Kept>
        <Kept shown={at("pictures")}>{() => <Pictures studio={studio} />}</Kept>
        <Kept shown={at("sound")}>{() => <Sounds studio={studio} />}</Kept>
        <Kept shown={at("notes")}>{() => <NoteList studio={studio} />}</Kept>
      </Pane>
      <Pane name="page">
        <Kept shown={["scenes", "pictures", "sound"].includes(studio.section())}>{() => <Script studio={studio} />}</Kept>
        <Kept shown={at("cast")}>{() => <CastPage studio={studio} />}</Kept>
        <Kept shown={at("notes")}>{() => <NotesPage studio={studio} />}</Kept>
        <Kept shown={at("variables")}>{() => <Variables studio={studio} />}</Kept>
        <Kept shown={at("look")}>{() => <Look studio={studio} />}</Kept>
      </Pane>
      <Pane name="stage" visible={settings().stage}>
        <Stage rehearsal={rehearsal} />
        <Kept shown={studio.scripting()}>{() => <Inspector studio={studio} />}</Kept>
      </Pane>
    </Panes>
  );
}

/** Keeps what was looked at as it was left. */
export function Kept(props: { shown: boolean; children: () => JSX.Element }): JSX.Element {
  const seen = signal(false);
  return (
    <If when={props.shown || seen()}>
      {() => {
        queueMicrotask(() => seen.set(true));
        return <View class={props.shown ? "flex-1" : "hidden"}>{props.children()}</View>;
      }}
    </If>
  );
}
