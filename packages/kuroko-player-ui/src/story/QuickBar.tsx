import { Text, View } from "nsh";
import { Button } from "nsh/base";

import { type QuickName, quickActions } from "../parts";
import type { Player } from "../player";
import { FrameContext, Icon, type IconName, PRESSABLE, useSounds } from "../ui";
import { bare } from "./look";

const ICONS: Readonly<Record<QuickName, IconName>> = {
  save: "save",
  load: "load",
  quickSave: "quickSave",
  quickLoad: "quickLoad",
  previousChoice: "previousChoice",
  nextChoice: "nextChoice",
  auto: "auto",
  skip: "skip",
  backlog: "backlog",
  glossary: "glossary",
  hide: "hide",
  settings: "settings",
};

interface QuickActionProps {
  icon: IconName;
  label: string;
  /** Turned on, for the modes. */
  on?: boolean;
  disabled?: boolean;
  onPress: () => void;
}

function QuickAction(props: QuickActionProps) {
  const frame = FrameContext();
  const { moved } = useSounds(() => !props.disabled);
  return (
    <Button
      {...moved}
      accessibilityLabel={props.label}
      selected={props.on}
      disabled={props.disabled}
      onPress={props.onPress}
      hitSlop={{ top: 4, bottom: 4 }}
      class={`group h-9 flex-row items-center gap-1.5 rounded-(--radius) ${props.on ? "bg-primary" : "hover:bg-dialogue-foreground/12"} ${frame().compact ? "w-11 justify-center" : "px-2.5"} ${PRESSABLE}`}
    >
      <Icon name={props.icon} size="sm" class={props.on ? "tint-primary-foreground" : "tint-dialogue-muted group-hover:tint-dialogue-foreground"} />
      <If when={!frame().compact}>
        <Text class={`text-sm ${props.on ? "text-primary-foreground" : "text-dialogue-muted group-hover:text-dialogue-foreground"}`}>
          {props.label}
        </Text>
      </If>
    </Button>
  );
}

/** The modes, which stay on. */
const ON: ReadonlySet<QuickName> = new Set(["auto", "skip"]);

/** The actions a reader wants without leaving the page. */
export function QuickBar(props: { player: Player; /** Only a drawing of itself. */ drawn?: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  return (
    <View
      class="flex-row justify-end px-3 pb-2"
      accessibilityElementsHidden={props.drawn}
      style={{ pointerEvents: props.drawn ? "none" : "box-none" }}
    >
      <View
        class={`flex-row ${frame().compact ? "flex-1 justify-between" : "gap-0.5"} ${bare(player) ? "rounded-(--radius) bg-dialogue-ground" : ""}`}
        style={{ pointerEvents: "box-none" }}
      >
        <Each of={quickActions(player)} key={(action) => action.id}>
          {(action) => (
            <QuickAction
              icon={ICONS[action().id]}
              label={action().label}
              on={ON.has(action().id) ? action().on : undefined}
              disabled={!action().enabled}
              onPress={() => action().run()}
            />
          )}
        </Each>
      </View>
    </View>
  );
}
