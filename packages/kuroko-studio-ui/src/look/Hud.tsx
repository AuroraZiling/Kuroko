import { Image, type JSX, Text, View } from "nsh";
import { Radio, RadioGroup } from "nsh/base";

import type { HudItem, HudPosition } from "../native/types";
import { variableOptions } from "../script/variables";
import type { Studio } from "../studio";
import { Button, Empty, Field, IconButton, RING, Section, Sheet, Suggest, Switch, TextInput } from "../ui";
import { t, told, w } from "../words";
import { pictureOf } from "./Theme";

const CORNERS: { value: HudPosition; title: string; at: string }[] = [
  { value: "top-left", title: w("Top left"), at: "left-2.5 top-2.5" },
  { value: "top-right", title: w("Top right"), at: "right-2.5 top-2.5" },
  { value: "bottom-left", title: w("Bottom left"), at: "left-2.5 bottom-11" },
  { value: "bottom-right", title: w("Bottom right"), at: "right-2.5 bottom-11" },
];

/** The values that stay in a corner of the screen while the story goes on. */
export function HudPanel(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const hud = () => studio.snapshot().theme.hud;
  const items = () => hud().items;
  const known = () => variableOptions(studio.snapshot());
  const write = (next: readonly HudItem[]) => studio.setTheme(["hud", "items"], next.map((item) => ({ ...item })));
  const change = (at: number, part: Partial<HudItem>) =>
    write(items().map((item, index) => (index === at ? { ...item, ...part } : item)));
  const add = () => {
    const next = known().find(({ value }) => !items().some((item) => item.expr === value)) ?? known()[0];
    if (!next) return;
    const label = next.value.split(".").at(-1)!.replaceAll("_", " ");
    // The first one is meant to be seen.
    if (items().length === 0) studio.setTheme(["hud", "enabled"], true);
    write([...items(), { label: label.charAt(0).toUpperCase() + label.slice(1), expr: next.value }]);
  };
  return (
    <Sheet>
      <If
        when={items().length > 0}
        else={
          <Empty
            icon="variable"
            title={t("Keep something in sight")}
            hint={t("Affection, money, the day: a variable can stand in a corner while the story goes on.")}
          >
            <If
              when={known().length > 0}
              else={<Button variant="primary" icon="plus" onPress={() => studio.open("variables")}>{t("Make a variable first")}</Button>}
            >
              <Button variant="primary" icon="plus" onPress={add}>{t("Add a value")}</Button>
            </If>
          </Empty>
        }
      >
        <Section
          title={t("Values on screen")}
          hint={t("A name, and a variable or a calculation with some.")}
          actions={<Button size="sm" icon="plus" onPress={add}>{t("Add a value")}</Button>}
        >
          <View class="gap-2">
            <Each of={items()} key="index">
              {(item, index) => (
                <View class="flex-row items-center gap-1.5">
                  <View class="w-32">
                    <TextInput label={t("Name of value %{index}", { index: index() + 1 })} value={item().label} onChange={(label) => change(index(), { label })} />
                  </View>
                  <Suggest
                    class="flex-1"
                    label={t("Value %{index}", { index: index() + 1 })}
                    options={known()}
                    value={item().expr}
                    onChange={(expr) => expr && change(index(), { expr })}
                  />
                  <IconButton
                    size="sm"
                    icon="close"
                    label={t("Take %{label} away", { label: item().label })}
                    onPress={() => write(items().filter((_, other) => other !== index()))}
                  />
                </View>
              )}
            </Each>
          </View>
        </Section>
        <Section title={t("Where they stand")}>
          <View class="gap-4">
            <Switch
              label={t("Show them")}
              hint={t("Off, the game keeps them to itself.")}
              checked={hud().enabled}
              onChange={(enabled) => studio.setTheme(["hud", "enabled"], enabled)}
            />
            <Field layout="row" label={t("Corner")}>
              <Corners studio={studio} />
            </Field>
          </View>
        </Section>
      </If>
    </Sheet>
  );
}

/** The four corners on a small stage. The values stand in the one that is chosen. */
function Corners(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const hud = () => studio.snapshot().theme.hud;
  const look = () => studio.snapshot().look;
  return (
    <RadioGroup accessibilityLabel={t("Corner")} class="aspect-video w-80 overflow-hidden rounded-(--radius-card) bg-stage">
      <If when={pictureOf(studio)}>{(picture) => <Image src={picture()} class="absolute inset-0 object-cover" />}</If>
      <View
        class="absolute inset-x-3 bottom-2 h-7"
        style={{ backgroundColor: look().dialogue_bg, borderRadius: Math.min(look().radius_px / 2, 8) }}
      />
      <Each of={told(CORNERS)} key={({ value }) => value}>
        {(corner) => {
          const chosen = () => hud().position === corner().value;
          return (
            <Radio
              accessibilityLabel={corner().title}
              checked={chosen()}
              onChange={() => studio.setTheme(["hud", "position"], corner().value)}
              class={`absolute h-7 min-w-16 flex-row items-center justify-center whitespace-nowrap rounded-(--radius-control) transition-colors duration-120 ${corner().at} ${chosen() ? "" : "border border-dashed border-stage-foreground/70 bg-stage/40 hover:bg-stage/70"} ${RING}`}
              style={chosen() ? { backgroundColor: look().dialogue_bg } : {}}
            >
              <If when={chosen()}>
                <Text class="max-w-28 truncate px-2.5 text-note font-semibold" style={{ color: look().dialogue_text }}>
                  {hud().items[0]?.label ?? ""}
                </Text>
              </If>
            </Radio>
          );
        }}
      </Each>
    </RadioGroup>
  );
}
