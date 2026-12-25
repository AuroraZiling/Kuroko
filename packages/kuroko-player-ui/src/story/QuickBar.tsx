import { signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { t } from "nsh/i18n";

import { buttonOf } from "../pad/buttons";
import { PadContext } from "../pad/pad";
import { type QuickName, quickActions } from "../parts";
import type { Player } from "../player";
import { FrameContext, Glyph, Icon, type IconName, PRESSABLE, useControl } from "../ui";
import { bare } from "./look";

const ICONS: Readonly<Record<QuickName, IconName>> = {
  endReplay: "end",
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
  /** The button of the controller that does it, while one is used; empty for none. */
  button: string;
  label: string;
  /** Turned on, for the modes. */
  on?: boolean;
  disabled?: boolean;
  /** Its words stand beside the icon. */
  words: boolean;
  /** The keyboard comes to it. */
  reached: boolean;
  onPress: () => void;
}

function QuickAction(props: QuickActionProps) {
  const { moved, press, ring } = useControl(() => props.onPress(), {
    silent: true,
    label: () => props.label,
    state: () => (props.on ? t("voicing.checked") : ""),
    enabled: () => !props.disabled,
  });
  return (
    <Button
      {...moved}
      accessibilityLabel={props.label}
      selected={props.on}
      focusable={props.reached}
      disabled={props.disabled}
      onPress={press}
      hitSlop={{ top: 4, bottom: 4 }}
      class={`group h-9 flex-row items-center gap-1.5 rounded-(--radius) ${props.on ? "bg-primary" : "hover:bg-dialogue-foreground/12"} ${props.words ? "px-2.5" : "w-11 justify-center"} ${PRESSABLE} ${ring()}`}
    >
      <If
        when={props.words && props.button}
        else={<Icon name={props.icon} size="sm" class={props.on ? "tint-primary-foreground" : "tint-dialogue-muted group-hover:tint-dialogue-foreground"} />}
      >
        <Glyph button={props.button} dialogue />
      </If>
      <If when={props.words}>
        <Text class={`text-sm ${props.on ? "text-primary-foreground" : "text-dialogue-muted group-hover:text-dialogue-foreground"}`}>
          {props.label}
        </Text>
      </If>
    </Button>
  );
}

/** The modes, which stay on. */
const ON: ReadonlySet<QuickName> = new Set(["auto", "skip"]);

/** How wide the actions are with their words, once they were seen. */
const widths = signal<Readonly<Record<string, number>>>({});

/** The actions a reader wants without leaving the page. */
export function QuickBar(props: { player: Player; /** Only a drawing of itself. */ drawn?: boolean; /** There is no box under it. */ ground?: boolean }) {
  const { player } = props;
  const frame = FrameContext();
  const pad = PadContext();
  const button = (name: QuickName) => (pad?.used() && name !== "endReplay" ? buttonOf(player.preferences(), name) : "");
  const room = signal(Number.POSITIVE_INFINITY);
  const all = () => quickActions(player).map(({ id, label }) => `${label} ${button(id)}`).join("|");
  // Some languages need more room than there is: icons alone do then.
  const words = () => !frame().compact && (widths()[all()] ?? 0) <= room();
  return (
    <View
      class="flex-row justify-end px-3 pb-2"
      onLayout={({ bounds }) => room.set(bounds.size.width - 24)}
      accessibilityElementsHidden={props.drawn}
      style={{ pointerEvents: props.drawn ? "none" : "box-none" }}
    >
      <View
        onLayout={({ bounds }) => {
          const key = all();
          if (words() && widths()[key] !== bounds.size.width) widths.update((was) => ({ ...was, [key]: bounds.size.width }));
        }}
        class={`flex-row ${frame().compact ? "flex-1 justify-between" : "shrink-0 gap-0.5"} ${props.ground || bare(player) ? "rounded-(--radius) bg-dialogue-ground" : ""}`}
        style={{ pointerEvents: "box-none" }}
      >
        <Each of={quickActions(player)} key={(action) => action.id}>
          {(action) => (
            <QuickAction
              icon={ICONS[action().id]}
              label={action().label}
              button={button(action().id)}
              on={ON.has(action().id) ? action().on : undefined}
              disabled={!action().enabled}
              words={words()}
              reached={!props.drawn && !frame().picture}
              onPress={() => action().run()}
            />
          )}
        </Each>
      </View>
    </View>
  );
}
