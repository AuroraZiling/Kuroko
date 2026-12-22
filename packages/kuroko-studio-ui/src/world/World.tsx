import { effect, type JSX, untracked, View } from "nsh";
import type { DockAreaRef } from "nsh/base";

import { Workbench } from "../shell/Workbench";
import type { Studio } from "../studio";
import { Empty } from "../ui";
import { Character } from "./Character";
import { CastList, LoreList } from "./Lists";
import { Page } from "./Page";
import { Variables } from "./Variables";

/** The bible: who is in the story, what its world is like, and what it counts. */
export function World(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  let area: DockAreaRef | undefined;
  effect(() => {
    const panel = studio.topic().kind === "variables" ? "variables" : "topic";
    if (untracked(() => studio.workspace()) === "world") queueMicrotask(() => area?.selectPanel(panel));
  });
  return (
    <Workbench
      name="world"
      ref={(ref) => {
        area = ref;
      }}
      panels={{
        cast: { title: "Cast", icon: "person", render: () => <CastList studio={studio} /> },
        lore: { title: "Lorebook", icon: "book", render: () => <LoreList studio={studio} /> },
        topic: { title: "Card or page", icon: "scene", render: () => <Topic studio={studio} /> },
        variables: { title: "Variables", icon: "variable", render: () => <Variables studio={studio} /> },
      }}
      layout={{
        left: {
          size: 250,
          layout: {
            type: "split",
            axis: "vertical",
            children: [
              { type: "tabs", panels: ["cast"] },
              { type: "tabs", panels: ["lore"] },
            ],
          },
        },
        center: { type: "tabs", panels: ["topic", "variables"] },
      }}
    />
  );
}

function Topic(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const shown = () => {
    const topic = studio.topic();
    return topic.kind === "variables" ? [] : [topic];
  };
  return (
    <View class="flex-1">
      <Each of={shown()} key={(topic) => `${topic.kind}:${topic.id}`}>
        {(topic) =>
          topic().kind === "page" ? (
            <Page studio={studio} file={topic().id} />
          ) : (
            <If when={studio.character(topic().id)}>{(character) => <Character studio={studio} character={character} />}</If>
          )
        }
      </Each>
      <If when={shown().length === 0}>
        <Empty icon="person" title="Nothing is open" hint="Choose a character or a page on the left." />
      </If>
    </View>
  );
}
