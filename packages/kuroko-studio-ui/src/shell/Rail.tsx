import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import { problemsOf } from "../script/Problems";
import { settings } from "../settings";
import type { Section, Studio } from "../studio";
import { counted, Icon, type IconName, RING, Tooltip } from "../ui";
import { t, w } from "../words";
import { toggleChecks } from "./drawer";
import { toggleList } from "./lists";

/** What the rail leads to, in the order of its keys. */
export const SECTIONS: readonly { section: Section; title: string; icon: IconName }[] = [
  { section: "scenes", title: w("Scenes"), icon: "scene" },
  { section: "cast", title: w("Cast"), icon: "person" },
  { section: "pictures", title: w("Pictures"), icon: "image" },
  { section: "sound", title: w("Sound"), icon: "music" },
  { section: "notes", title: w("Notes"), icon: "book" },
  { section: "variables", title: w("Variables"), icon: "variable" },
  { section: "look", title: w("Look"), icon: "palette" },
  { section: "languages", title: w("Languages"), icon: "languages" },
];

/** Everything a game is made of, and what is wrong with it. It stays where it is, whatever is open. */
export function Rail(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const at = (section: Section) => studio.view() === "write" && studio.section() === section;
  const problems = () => problemsOf(studio);
  // The worst come first.
  const broken = () => problems()[0]?.severity === "error";
  return (
    <View role="toolbar" accessibilityLabel={t("Parts of the game")} class="w-20 gap-1 px-1.5 pt-1 pb-2">
      <Each of={SECTIONS as (typeof SECTIONS)[number][]} key={({ section }) => section}>
        {(item, index) => (
          <Item
            icon={item().icon}
            title={t(item().title)}
            keys={`mod+${index() + 1}`}
            selected={at(item().section)}
            onPress={() => (at(item().section) ? toggleList(studio) : studio.open(item().section))}
          />
        )}
      </Each>
      <View class="flex-1" />
      <Item
        icon={problems().length === 0 ? "check" : broken() ? "error" : "warning"}
        tint={problems().length === 0 ? undefined : broken() ? "tint-destructive" : "tint-warning"}
        title={problems().length > 0 ? counted(problems().length, "problem") : t("Problems")}
        label={problems().length > 0 ? undefined : t("Problems and missing files")}
        keys="mod+shift+m"
        selected={settings().problems}
        onPress={() => toggleChecks(studio)}
      />
    </View>
  );
}

interface ItemProps {
  icon: IconName;
  tint?: string;
  title: string;
  /** What it is called where its title says too little. */
  label?: string;
  keys: string;
  selected: boolean;
  onPress: () => void;
}

function Item(props: ItemProps): JSX.Element {
  return (
    <Base
      accessibilityLabel={props.label ?? props.title}
      accessibilityState={{ selected: props.selected }}
      onPress={props.onPress}
      class={`h-14 items-center justify-center gap-1 rounded-(--radius-card) transition-colors duration-120 ${props.selected ? "bg-selected" : "hover:bg-hover active:bg-press"} ${RING}`}
    >
      <Icon name={props.icon} size="rail" class={props.tint ?? (props.selected ? "tint-foreground" : "tint-muted-foreground")} />
      <Text class={`text-note ${props.selected ? "font-semibold text-foreground" : "font-medium text-muted-foreground"}`}>{props.title}</Text>
      <Tooltip label={props.label ?? props.title} keys={props.keys} placement="right" />
    </Base>
  );
}
