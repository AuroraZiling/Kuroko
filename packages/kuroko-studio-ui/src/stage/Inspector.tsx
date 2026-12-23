import { computed, type JSX, Scroll, Text, View } from "nsh";

import { CardForm } from "../script/CardForm";
import { SpeakerForm } from "../script/Blocks";
import { directiveIcon, directiveName, directiveTitle } from "../script/directives";
import { change, type Passage, passage } from "../script/passage";
import type { DocNode } from "../native/types";
import type { Studio } from "../studio";
import { Icon, type IconName } from "../ui";

const text = (value: unknown): string => (typeof value === "string" ? value : "");
const child = (block: DocNode, type: string) => block.content?.find((node) => node.type === type);

/** What the passage at the caret is made of, whichever editor it is in. */
export function Inspector(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const at = computed(() => passage(studio));
  const kind = () => {
    const now = at();
    if (now === null) return "none";
    if (now.block.type === "dialogue_block") return "line";
    if (now.block.type === "directive_card" || now.block.type === "call_block") return "card";
    return "none";
  };
  return (
    <View class="mx-4 flex-1 border-t border-border">
      <If when={kind() === "none"}>
        <Text class="pt-4 text-center text-note text-pretty text-faint">
          Put the caret in a line somebody says, or on a card of the staging, to change how it is done.
        </Text>
      </If>
      <If when={kind() !== "none"}>
        <Scroll class="flex-1">
          <View class="gap-3 py-4">
            <If when={kind() === "line"} else={<CardAt studio={studio} at={at()!} />}>
              <LineAt studio={studio} at={at()!} />
            </If>
          </View>
        </Scroll>
      </If>
    </View>
  );
}

function Title(props: { icon: IconName; title: string }): JSX.Element {
  return (
    <View class="flex-row items-center gap-2 pb-0.5">
      <Icon name={props.icon} size="sm" class="tint-muted-foreground" />
      <Text role="header" class="text-body font-semibold text-foreground">{props.title}</Text>
    </View>
  );
}

function CardAt(props: { studio: Studio; at: Passage }): JSX.Element {
  const source = () => text(props.at.block.attrs?.["source"]);
  const name = () => directiveName(source());
  return (
    <>
      <Title icon={directiveIcon(name())} title={directiveTitle(name())} />
      <CardForm studio={props.studio} source={source()} onChange={(next) => change(props.studio, props.at, { source: next })} />
    </>
  );
}

function LineAt(props: { studio: Studio; at: Passage }): JSX.Element {
  const attrs = () => child(props.at.block, "speaker")?.attrs ?? {};
  return (
    <>
      <Title icon="speech" title="Line" />
      <SpeakerForm
        studio={props.studio}
        speaker={text(attrs()["speaker"])}
        displayAs={text(attrs()["display_as"])}
        expression={text(attrs()["expression"])}
        voice={text(attrs()["voice"])}
        onChange={(changed) => change(props.studio, props.at, changed, "speaker")}
      />
    </>
  );
}
