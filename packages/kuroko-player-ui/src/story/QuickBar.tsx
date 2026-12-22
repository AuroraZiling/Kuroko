import { Text, View } from "nsh";
import { Button } from "nsh/base";

import { type Player, QUICK_SLOT } from "../player";
import { FrameContext, Icon, type IconName, PRESSABLE } from "../ui";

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
  return (
    <Button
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

/** The actions a reader wants without leaving the page. */
export function QuickBar(props: { player: Player; /** Only a drawing of itself. */ drawn?: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  return (
    <View
      class={`flex-row px-3 pb-2 ${frame().compact ? "justify-between" : "justify-end gap-0.5"}`}
      accessibilityElementsHidden={props.drawn}
      style={{ pointerEvents: props.drawn ? "none" : "box-none" }}
    >
      <QuickAction icon="save" label="Save" onPress={() => player.openPage("save")} />
      <QuickAction icon="load" label="Load" onPress={() => player.openPage("load")} />
      <QuickAction icon="quickSave" label="Q.Save" onPress={() => void player.save(QUICK_SLOT)} />
      <QuickAction icon="quickLoad" label="Q.Load" disabled={!player.saves().has(QUICK_SLOT)} onPress={() => player.askLoad(QUICK_SLOT)} />
      <QuickAction icon="auto" label="Auto" on={player.auto()} onPress={() => player.toggleAuto()} />
      <QuickAction icon="skip" label="Skip" on={player.skipping()} onPress={() => (player.skipping() ? player.stopSkip() : player.startSkip())} />
      <QuickAction icon="backlog" label="Backlog" onPress={() => player.openPage("backlog")} />
      <QuickAction icon="hide" label="Hide" onPress={() => player.toggleHidden()} />
      <QuickAction icon="settings" label="Config" onPress={() => player.openPage("settings")} />
    </View>
  );
}
