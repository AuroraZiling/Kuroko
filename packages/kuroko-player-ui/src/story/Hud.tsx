import { Text, View } from "nsh";
import { t } from "nsh/i18n";

import { OwnPart, partProps } from "../parts";
import type { Player } from "../player";
import type { Json } from "../runtime/protocol";
import { FrameContext } from "../ui";
import { blur } from "./Dialogue";

/** A script value as the player reads it. */
export function display(value: Json): string {
  if (typeof value === "boolean") return value ? t("story.yes") : t("story.no");
  if (Array.isArray(value)) return value.length === 0 ? "–" : value.map(display).join(", ");
  if (typeof value === "number") return Number.isInteger(value) ? String(value) : value.toFixed(2).replace(/0$/, "");
  return value === null || value === "" ? "–" : String(value);
}

const CORNERS = {
  "top-left": "left-6",
  "top-right": "right-6",
  "bottom-left": "left-6",
  "bottom-right": "right-6",
} as const;

/** The space over values at the top of the stage, and under those at its foot. */
const [HEAD, FOOT] = [20, 24];

export interface HudProps {
  player: Player;
  /** How much of the stage's top and of its foot the dialogue box takes: the values stand clear of it. */
  taken: { top: number; bottom: number };
}

/** The story's values over the stage, in the game's own way if it has one. They only show: they change in the script. */
export function Hud(props: HudProps) {
  const { player } = props;
  const Own = player.custom.hud;
  if (Own === null) return <Values {...props} />;
  const own = partProps(player, FrameContext());
  return (
    <If when={player.view()?.hud != null}>
      <OwnPart player={player} part="hud" fallback={() => <Values {...props} />}>
        <Own {...own} />
      </OwnPart>
    </If>
  );
}

/** The values `theme.json` names, in a corner of the stage. */
function Values(props: HudProps) {
  const { player } = props;
  const frame = FrameContext();
  const values = () => player.view()?.hud ?? [];
  const low = () => player.game().hud.startsWith("bottom");
  return (
    <If when={values().length > 0}>
      <View
        class={`pointer-events-none absolute flex-row flex-wrap gap-2 ${CORNERS[player.game().hud]}`}
        style={{ maxWidth: frame().width * 0.6, ...(low() ? { bottom: Math.max(FOOT, props.taken.bottom) } : { top: Math.max(HEAD, props.taken.top) }) }}
      >
        <Each of={values()} key="index">
          {(item) => (
            <View
              accessible
              accessibilityLabel={`${item().label}: ${display(item().value)}`}
              class="h-9 flex-row items-center gap-2.5 whitespace-nowrap rounded-(--radius) border border-dialogue-border bg-dialogue-ground px-3.5"
              style={{ backdropFilter: blur(player) }}
            >
              <Text class="text-sm text-dialogue-muted">{item().label}</Text>
              <Text class="text-base font-semibold text-dialogue-foreground tabular-nums">{display(item().value)}</Text>
            </View>
          )}
        </Each>
      </View>
    </If>
  );
}
