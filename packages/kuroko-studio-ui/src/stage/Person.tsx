import { type JSX, Scroll, Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";
import type { CharacterSnapshot } from "kuroko-player-ui";

import { IconButton, RING, Tooltip } from "../ui";
import { PictureOption } from "./PictureOption";
import type { Rehearsal } from "./rehearsal";

/** Where the script's named places are, from `far_left` to `far_right`. */
export const PLACES: readonly { name: string; x: number }[] = [
  { name: "Far left", x: 0.15 },
  { name: "Left", x: 0.25 },
  { name: "Center left", x: 0.35 },
  { name: "Center", x: 0.5 },
  { name: "Center right", x: 0.65 },
  { name: "Right", x: 0.75 },
  { name: "Far right", x: 0.85 },
];

/** How somebody is on the stage from this line on: their expression and their place. */
export function Person(props: { rehearsal: Rehearsal; character: CharacterSnapshot }): JSX.Element {
  const { rehearsal } = props;
  const { studio } = rehearsal;
  const card = () => studio.character(props.character.id);
  const sprites = () => card()?.sprites ?? {};
  const expressions = () => {
    const known = Object.keys(sprites());
    const now = props.character.expression;
    return known.includes(now) ? known : [...known, now];
  };
  const layers = (expression: string) => {
    const sprite = sprites()[expression];
    return sprite === undefined || sprite.missing.length > 0 ? [] : sprite.layers.map((file) => studio.url(file));
  };
  const place = () => (props.character.y === 1 ? PLACES.find(({ x }) => x === props.character.x) : undefined);
  const open = () => {
    studio.person.set(props.character.id);
    studio.open("cast");
  };
  return (
    <View class="w-79 gap-3" testID="person">
      <View class="h-7 flex-row items-center gap-2">
        <View class="size-2.5 rounded-full" style={{ backgroundColor: props.character.color }} />
        <Text role="header" class="truncate flex-1 text-body font-semibold text-foreground">{props.character.name}</Text>
        <IconButton size="sm" icon="person" label={`Open ${props.character.name}'s card`} onPress={open} />
      </View>
      {/* The first rows are in sight, and the start of the next. */}
      <Scroll class="-mx-1 max-h-60">
        <RadioGroup accessibilityLabel="Expression" class="flex-row flex-wrap gap-1 px-1 py-0.5">
          <Each of={expressions()} key={(expression) => expression}>
            {(expression) => (
              <PictureOption
                shape="face"
                name={expression()}
                layers={layers(expression())}
                description={sprites()[expression()]?.description}
                checked={props.character.expression === expression()}
                first={props.character.expression === expression()}
                onChoose={() => rehearsal.express(props.character.id, expression())}
              />
            )}
          </Each>
        </RadioGroup>
      </Scroll>
      <View class="gap-1.5">
        <View class="flex-row items-baseline">
          <Text class="flex-1 text-note font-medium text-muted-foreground">Place</Text>
          <Text class="text-note text-faint tabular-nums">{place()?.name ?? `${props.character.x}, ${props.character.y}`}</Text>
        </View>
        <RadioGroup accessibilityLabel="Place" axis="horizontal" class="flex-row rounded-(--radius-card) bg-track p-0.5">
          <Each of={PLACES as { name: string; x: number }[]} key={({ name }) => name}>
            {(slot) => (
              <Radio
                checked={place()?.name === slot().name}
                accessibilityLabel={slot().name}
                onChange={() => rehearsal.put(props.character.id, slot().x, 1)}
                class={`group h-7.5 flex-1 items-center justify-center rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press checked:bg-raised checked:shadow-sm ${RING}`}
              >
                <View class="size-1.5 rounded-full bg-faint group-checked:size-2.5 group-checked:bg-accent" />
                <Tooltip label={slot().name} />
              </Radio>
            )}
          </Each>
        </RadioGroup>
      </View>
      <Text class="text-note text-faint">From this line on.</Text>
    </View>
  );
}
