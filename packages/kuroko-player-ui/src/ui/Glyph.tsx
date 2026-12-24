import { Text, View } from "nsh";
import { t } from "nsh/i18n";

import { type PadButton, roles, signOf } from "../pad/buttons";
import { PadContext } from "../pad/pad";
import { Icon } from "./Icon";
import { Presence } from "./Presence";

/** The sign of a button on the controller that is used. It never speaks: what stands beside it does. */
export function Glyph(props: { button: string; /** On the ground of the dialogue, and not of a menu. */ dialogue?: boolean }) {
  const pad = PadContext();
  const sign = () => (pad === null ? null : signOf(pad.family(), props.button));
  const [line, text, tint] = props.dialogue
    ? ["border-dialogue-muted", "text-dialogue-foreground", "tint-dialogue-foreground"]
    : ["border-muted-foreground", "text-foreground", "tint-foreground"];
  return (
    <If when={sign()}>
      {(sign) => (
        <View
          accessibilityElementsHidden
          class={`h-5 min-w-5 items-center justify-center border ${line} ${sign().round ? "rounded-full" : "rounded-md px-1"}`}
        >
          <If when={sign().icon} else={<Text class={`text-xs leading-none font-semibold ${text}`}>{sign().words}</Text>}>
            {(icon) => <Icon name={icon()} size={11} class={tint} />}
          </If>
        </View>
      )}
    </If>
  );
}

/** What the buttons do in the menu, at its foot while a controller is used. */
export function Hints(props: { turn: boolean }) {
  const pad = PadContext();
  if (pad === null) return null;
  const hint = (buttons: readonly PadButton[], words: string) => (
    <View class="flex-row items-center gap-2">
      <Each of={buttons} key={(button) => button}>
        {(button) => <Glyph button={button()} />}
      </Each>
      <Text class="text-sm text-muted-foreground">{words}</Text>
    </View>
  );
  return (
    <Presence when={pad.used()}>
      <View testID="hints" class="flex-row justify-end gap-6 pb-6" accessibilityElementsHidden>
        <If when={props.turn}>{hint(["left_shoulder", "right_shoulder"], t("hints.pages"))}</If>
        {hint([roles(pad.family()).back], t("hints.back"))}
        {hint([roles(pad.family()).choose], t("hints.choose"))}
      </View>
    </Presence>
  );
}
