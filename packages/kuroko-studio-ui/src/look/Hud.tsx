import { type JSX, Scroll, View } from "nsh";

import type { HudItem, HudPosition } from "../native/types";
import { variableOptions } from "../script/CardForm";
import type { Studio } from "../studio";
import { Button, Empty, Field, IconButton, Section, Select, Suggest, Switch, TextInput } from "../ui";

const CORNERS: { value: HudPosition; title: string }[] = [
  { value: "top-left", title: "Top left" },
  { value: "top-right", title: "Top right" },
  { value: "bottom-left", title: "Bottom left" },
  { value: "bottom-right", title: "Bottom right" },
];

/** The values that stay in a corner of the screen while the story goes on. */
export function HudPanel(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const hud = () => studio.snapshot().theme.hud;
  const items = () => hud().items;
  const write = (next: readonly HudItem[]) => studio.setTheme(["hud", "items"], next.map((item) => ({ ...item })));
  const change = (at: number, part: Partial<HudItem>) =>
    write(items().map((item, index) => (index === at ? { ...item, ...part } : item)));
  const add = () => {
    const known = variableOptions(studio.snapshot());
    const next = known.find(({ value }) => !items().some((item) => item.expr === value)) ?? known[0];
    if (!next) return;
    const label = next.value.split(".").at(-1)!.replaceAll("_", " ");
    write([...items(), { label: label.charAt(0).toUpperCase() + label.slice(1), expr: next.value }]);
  };
  return (
    <Scroll class="flex-1">
      <View class="gap-7 px-4 py-4">
        <Section title="Values on screen">
          <View class="gap-2.5">
            <Switch
              label="Show them"
              hint="They stand in a corner while the story goes on."
              checked={hud().enabled}
              onChange={(enabled) => studio.setTheme(["hud", "enabled"], enabled)}
            />
            <Field layout="row" label="Corner">
              <Select
                label="Corner"
                options={CORNERS}
                value={hud().position}
                onChange={(position) => position && studio.setTheme(["hud", "position"], position)}
              />
            </Field>
          </View>
        </Section>
        <Section
          title="What they show"
          hint="A name, and a variable or a calculation with some."
          actions={
            <Button size="sm" icon="plus" disabled={variableOptions(studio.snapshot()).length === 0} onPress={add}>
              Add a value
            </Button>
          }
        >
          <If when={items().length === 0}>
            <Empty icon="variable" title="Nothing is shown" hint="Add a variable the reader should keep an eye on." />
          </If>
          <View class="gap-2">
            <Each of={items()} key="index">
              {(item, index) => (
                <View class="flex-row items-center gap-1.5">
                  <View class="w-28">
                    <TextInput label={`Name of value ${index() + 1}`} value={item().label} onChange={(label) => change(index(), { label })} />
                  </View>
                  <Suggest
                    class="flex-1"
                    label={`Value ${index() + 1}`}
                    options={variableOptions(studio.snapshot())}
                    value={item().expr}
                    onChange={(expr) => expr && change(index(), { expr })}
                  />
                  <IconButton
                    size="sm"
                    icon="close"
                    label={`Take ${item().label} away`}
                    onPress={() => write(items().filter((_, other) => other !== index()))}
                  />
                </View>
              )}
            </Each>
          </View>
        </Section>
      </View>
    </Scroll>
  );
}
