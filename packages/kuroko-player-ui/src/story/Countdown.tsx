import { reduceMotion, Text, View } from "nsh";
import { t } from "nsh/i18n";

import { rightToLeft } from "../language";
import type { TimeLeft } from "../runtime/game-ui";
import { Icon } from "../ui";

/** The time that is left for a choice: a bar that empties, and the seconds. It lies over the options. */
export function Countdown(props: { time: TimeLeft }) {
  const time = () => props.time;
  // Who asked for less motion sees it go down once a second.
  const part = () => (reduceMotion() ? Math.ceil(time().part * 10) / 10 : time().part);
  const from = () => (rightToLeft() ? "right" : "left");
  return (
    <View
      role="timer"
      accessible
      accessibilityLabel={t("story.timeLeft", { count: time().seconds })}
      class="pointer-events-none h-9 flex-row items-center gap-3 rounded-(--radius) border border-dialogue-border bg-dialogue-ground px-4"
    >
      <Icon name="time" size="sm" class="tint-dialogue-muted" />
      <View class="h-1.5 flex-1 overflow-hidden rounded-full bg-dialogue-foreground/20">
        <View
          class="h-full w-full rounded-full bg-primary duration-100 ease-linear motion-reduce:duration-0"
          style={{ transitionProperty: "transform", transformOrigin: from(), transform: [{ scaleX: part() }] }}
        />
      </View>
      <Text class="w-10 text-end text-sm font-medium text-dialogue-foreground tabular-nums">
        {t("settings.seconds", { count: time().seconds })}
      </Text>
    </View>
  );
}
