import { type InputRef, type JSX, Text, View } from "nsh";

import type { Flow } from "../native/types";
import { counted, IconButton, Tabs, TextInput } from "../ui";
import { t } from "../words";
import { countOf, type Kind } from "./finding";

export interface FinderProps {
  flow: Flow;
  kind: Kind;
  query: string;
  /** How many parts are found; `null` while nothing is looked for. */
  found: number | null;
  /** Which of them the map went to last. */
  at: number | null;
  onKind: (kind: Kind) => void;
  onQuery: (query: string) => void;
  /** Goes on to the next one, or back. */
  onStep: (by: number) => void;
  /** The field, for who brings the keyboard there. */
  ref: (field: InputRef) => void;
}

/** Looks for a part of the story by its words, or for those of a kind. It only shows them: the script stays where it is. */
export function Finder(props: FinderProps): JSX.Element {
  const numbered = (label: string, kind: Kind) => {
    const count = countOf(props.flow, kind);
    return { value: kind, label: count === 0 ? label : `${label} ${count}` };
  };
  return (
    <View role="group" accessibilityLabel={t("Find on the map")} class="flex-row items-center gap-1.5">
      <TextInput
        label={t("Find a part")}
        icon="search"
        placeholder={t("Find a part")}
        class="w-46 h-8"
        value={props.query}
        onInput={props.onQuery}
        onEnter={() => props.onStep(1)}
        onCancel={() => props.onQuery("")}
        ref={props.ref}
      />
      <Tabs
        look="quiet"
        size="sm"
        label={t("Which parts")}
        value={props.kind}
        onChange={props.onKind}
        items={[
          numbered(t("All"), "all"),
          numbered(t("Endings"), "endings"),
          numbered(t("Not reached"), "unreached"),
          numbered(t("Broken"), "broken"),
        ]}
      />
      <If when={props.found !== null}>
        <Text class="min-w-14 pl-1 text-center text-note text-muted-foreground tabular-nums">
          {props.found === 0 ? t("none") : props.at === null ? counted(props.found!, "part") : t("%{number} of %{count}", { number: props.at + 1, count: props.found! })}
        </Text>
        <IconButton icon="up" size="sm" label={t("The one before")} disabled={props.found === 0} onPress={() => props.onStep(-1)} />
        <IconButton icon="down" size="sm" label={t("The next one")} keys="enter" disabled={props.found === 0} onPress={() => props.onStep(1)} />
      </If>
    </View>
  );
}
