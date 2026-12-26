import { type JSX, Scroll, Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";
import type { CharacterSnapshot } from "kuroko-player-ui";

import { layersOf, spriteOf } from "../library/faces";
import { type Item, spaced } from "../library/items";
import { inFace } from "../library/trying";
import { IconButton, RING, Tooltip } from "../ui";
import { t } from "../words";
import { PictureOption } from "./PictureOption";
import type { Rehearsal } from "./rehearsal";
import { PLACES } from "./space";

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

  const preview = (expression: string) => {
    const { id } = props.character;
    const among = () => expressions().map((other): Item => ({ kind: "character", key: id, expression: other }));
    const now = () => props.character.expression;
    studio.viewer.show({ kind: "character", key: id, expression }, among, "alone", inFace(now(), now, (next) => rehearsal.express(id, next)));
  };

  /** What they wear and how they stand now. */
  const dress = () => ({ outfit: props.character.outfit, pose: props.character.pose });
  const place = () => (props.character.y === 1 ? PLACES.find(({ x }) => x === props.character.x) : undefined);
  const open = () => studio.openPerson(props.character.id);
  return (
    <View class="w-79 gap-3" testID="person">
      <View class="h-7 flex-row items-center gap-2">
        <View class="size-2.5 rounded-full" style={{ backgroundColor: props.character.color }} />
        <Text role="header" class="truncate flex-1 text-body font-semibold text-foreground">{props.character.name}</Text>
        <IconButton size="sm" icon="person" label={t("Open %{name}'s card", { name: props.character.name })} onPress={open} />
      </View>
      {/* The first rows are in sight, and the start of the next. */}
      <Scroll class="-mx-1 max-h-60">
        <RadioGroup accessibilityLabel={t("Expression")} class="flex-row flex-wrap gap-1 px-1 py-0.5">
          <Each of={expressions()} key={(expression) => expression}>
            {(expression) => (
              <PictureOption
                shape="face"
                character={card()}
                name={expression()}
                layers={layersOf(studio, card(), expression(), dress())}
                description={spriteOf(studio, card(), expression(), dress())?.description}
                checked={props.character.expression === expression()}
                first={props.character.expression === expression()}
                onPreview={() => preview(expression())}
                onChoose={() => rehearsal.express(props.character.id, expression())}
              />
            )}
          </Each>
        </RadioGroup>
      </Scroll>
      <Names
        label={t("Outfit")}
        names={card()?.outfits ?? []}
        value={props.character.outfit}
        onChange={(name) => rehearsal.dress(props.character.id, "outfit", name)}
      />
      <Names
        label={t("Pose")}
        names={card()?.poses ?? []}
        value={props.character.pose}
        onChange={(name) => rehearsal.dress(props.character.id, "pose", name)}
      />
      <View class="gap-1.5">
        <View class="flex-row items-baseline">
          <Text class="flex-1 text-note font-medium text-muted-foreground">{t("Place")}</Text>
          <Text class="text-note text-faint tabular-nums">{place() ? t(place()!.name) : `${props.character.x}, ${props.character.y}`}</Text>
        </View>
        <RadioGroup accessibilityLabel={t("Place")} axis="horizontal" class="flex-row rounded-(--radius-card) bg-track p-0.5">
          <Each of={PLACES as { name: string; x: number }[]} key={({ name }) => name}>
            {(slot) => (
              <Radio
                checked={place()?.name === slot().name}
                accessibilityLabel={t(slot().name)}
                onChange={() => rehearsal.put(props.character.id, slot().x, 1)}
                class={`group h-7.5 flex-1 items-center justify-center rounded-(--radius-control) transition-colors duration-120 hover:bg-hover active:bg-press checked:bg-raised checked:shadow-sm ${RING}`}
              >
                <View class="size-1.5 rounded-full bg-faint group-checked:size-2.5 group-checked:bg-accent" />
                <Tooltip label={t(slot().name)} />
              </Radio>
            )}
          </Each>
        </RadioGroup>
      </View>
      <Text class="text-note text-faint">{t("From this line on.")}</Text>
    </View>
  );
}

export interface NamesProps {
  label: string;
  names: readonly string[];
  value: string | undefined;
  onChange: (name: string) => void;
}

/** One of a few names of the script, where there is more than one. */
export function Names(props: NamesProps): JSX.Element {
  return (
    <If when={props.names.length > 1}>
      <View class="gap-1.5">
        <Text class="text-note font-medium text-muted-foreground">{props.label}</Text>
        <RadioGroup accessibilityLabel={props.label} class="flex-row flex-wrap gap-1">
          <Each of={props.names as string[]} key={(name) => name}>
            {(name) => (
              <Radio
                checked={props.value === name()}
                accessibilityLabel={spaced(name())}
                onChange={() => props.onChange(name())}
                class={`group h-7.5 max-w-full items-center justify-center rounded-(--radius-control) px-2.5 transition-colors duration-120 ${props.value === name() ? "bg-chosen" : "bg-track hover:bg-hover active:bg-press"} ${RING}`}
              >
                <Text class="truncate text-note text-muted-foreground group-checked:font-semibold group-checked:text-foreground">
                  {spaced(name())}
                </Text>
              </Radio>
            )}
          </Each>
        </RadioGroup>
      </View>
    </If>
  );
}
