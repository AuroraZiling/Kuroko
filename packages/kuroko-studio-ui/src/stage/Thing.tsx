import { type JSX, Text, View } from "nsh";
import type { CharacterSnapshot } from "kuroko-player-ui";

import { lookOf, spaced } from "../library/items";
import { Picture } from "../library/Lift";
import { Button, Slider } from "../ui";
import { t } from "../words";
import type { Rehearsal } from "./rehearsal";
import { HEIGHT, round } from "./space";

/** How a prop is on the stage from this line on: how large it is, and whether it stays. */
export function Thing(props: { rehearsal: Rehearsal; prop: CharacterSnapshot }): JSX.Element {
  const { rehearsal } = props;
  const look = () => lookOf(rehearsal.studio, { kind: "prop", key: props.prop.name });
  return (
    <View class="w-79 gap-3" testID="prop">
      <View class="flex-row items-center gap-2.5">
        <Picture whole layers={look().layers} icon={look().icon} class="size-9 rounded-(--radius-control)" />
        <Text role="header" class="min-w-0 flex-1 truncate text-body font-semibold text-foreground">{spaced(props.prop.name)}</Text>
        <Button size="sm" variant="ghost" onPress={() => rehearsal.away(props.prop.name)}>{t("Take it away")}</Button>
      </View>
      <View class="gap-0.5">
        <Text class="text-note font-medium text-muted-foreground">{t("Size")}</Text>
        <Slider
          label={t("Size")}
          min={0.05}
          max={1.5}
          step={0.05}
          format={(value) => `${Math.round(value * 100)}%`}
          value={round(props.prop.scale * HEIGHT)}
          onInput={(size) => rehearsal.swell(props.prop.id, size / HEIGHT)}
          onChange={(size) => rehearsal.resize(props.prop.name, round(size))}
        />
      </View>
      <Text class="text-note text-faint">{t("Of the stage's height, from this line on.")}</Text>
    </View>
  );
}
