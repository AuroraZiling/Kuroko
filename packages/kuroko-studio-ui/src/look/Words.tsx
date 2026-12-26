import { type JSX, View } from "nsh";
import type { InterfaceSound } from "kuroko-player-ui";

import { keyFor } from "../files";
import { AssetSelect } from "../script/AssetSelect";
import type { Json } from "../native/types";
import type { Studio } from "../studio";
import { Button, ColorInput, Field, IconButton, type Option, Section, Slider, Suggest, Switch, Tabs, TextInput } from "../ui";
import { t, told, w } from "../words";
import { colorsOf } from "./colors";

/** What an edge starts as: dark around light words, and the other way round. */
const START = { width: 2, below: { x: 0, y: 2, blur: 6 }, around: { blur: 8 } };

const SHADOWS = [
  { value: "none", label: w("None") },
  { value: "shadow", label: w("Below") },
  { value: "glow", label: w("Around") },
] as const;
type Shadow = (typeof SHADOWS)[number]["value"];

const points = (value: number) => (value === 0 ? t("None") : `${value} pt`);

/** What the letters have around them, for words that stand on the picture itself. `ink` can be read behind them. */
export function Edges(props: { studio: Studio; ink: string }): JSX.Element {
  const { studio } = props;
  const look = () => studio.snapshot().look;
  const set = (key: "outline" | "shadow" | "glow", value: Json) => studio.setTheme(["typography", key], value);
  const kind = (): Shadow => (look().shadow ? "shadow" : look().glow ? "glow" : "none");
  const shadow = () => look().shadow ?? look().glow;
  const take = (next: Shadow) => {
    const color = shadow()?.color ?? props.ink;
    // There is one or the other.
    if (next !== "shadow" && look().shadow) set("shadow", null);
    if (next !== "glow" && look().glow) set("glow", null);
    if (next === "shadow") set("shadow", { color, ...START.below });
    if (next === "glow") set("glow", { color, ...START.around });
  };
  const change = (change: { color?: string; blur?: number }) => {
    const now = shadow();
    if (now !== null) set(look().shadow ? "shadow" : "glow", { ...now, ...change });
  };
  return (
    <Section title={t("Edge of the words")} hint={t("For words right on the picture: let all of it through the dialogue box, and give the letters an edge.")}>
      <View class="gap-1.5">
        <Field layout="row" label={t("Text outline")}>
          <View class="pr-8">
            <Slider
              label={t("Text outline")}
              min={0}
              max={6}
              step={0.5}
              format={points}
              value={look().outline?.width ?? 0}
              onChange={(width, theirs) =>
                studio.unlessChanged(t("Text outline"), points(width), theirs === undefined ? undefined : points(theirs), () =>
                  set("outline", width === 0 ? null : { color: look().outline?.color ?? props.ink, width }),
                )
              }
            />
          </View>
        </Field>
        <If when={look().outline}>
          {(outline) => (
            <Field layout="row" label={t("Color of the outline")}>
              <View class="pr-8">
                <ColorInput
                  label={t("Color of the outline")}
                  swatches={colorsOf(studio.snapshot())}
                  value={outline().color}
                  onChange={(color, theirs) => studio.unlessChanged(t("Color of the outline"), color, theirs, () => set("outline", { ...outline(), color }))}
                />
              </View>
            </Field>
          )}
        </If>
        <Field layout="row" label={t("Shadow")}>
          <View class="flex-row pr-8">
            <Tabs label={t("Shadow of the words")} items={told(SHADOWS)} value={kind()} onChange={take} />
          </View>
        </Field>
        <If when={shadow()}>
          {(now) => (
            <>
              <Field layout="row" label={t("Color of the shadow")}>
                <View class="pr-8">
                  <ColorInput
                    label={t("Color of the shadow")}
                    alpha
                    swatches={colorsOf(studio.snapshot())}
                    value={now().color}
                    onChange={(color, theirs) => studio.unlessChanged(t("Color of the shadow"), color, theirs, () => change({ color }))}
                  />
                </View>
              </Field>
              <Field layout="row" label={t("Softness")}>
                <View class="pr-8">
                  <Slider
                    label={t("Softness of the shadow")}
                    min={0}
                    max={24}
                    format={(value) => `${value} pt`}
                    value={now().blur}
                    onChange={(blur, theirs) =>
                      studio.unlessChanged(t("Softness of the shadow"), points(blur), theirs === undefined ? undefined : points(theirs), () => change({ blur }))
                    }
                  />
                </View>
              </Field>
            </>
          )}
        </If>
      </View>
    </Section>
  );
}

/** The fonts a player may read in instead of the game's own. */
export function ReaderFonts(props: { studio: Studio; fonts: readonly Option[] }): JSX.Element {
  const { studio } = props;
  const chosen = () => studio.snapshot().look.reader_fonts;
  const turn = (font: string, on: boolean) => {
    const next = on ? [...chosen(), font] : chosen().filter((other) => other !== font);
    studio.setTheme(["typography", "reader_fonts"], next.length > 0 ? next : null);
  };
  const others = () => props.fonts.filter(({ value }) => value !== studio.snapshot().look.font_family);
  return (
    <Section title={t("Fonts for the player")} hint={t("Some read one font better than another. Players find these in the settings, beside the game's own.")}>
      <View class="gap-0.5">
        <Each of={others()} key={({ value }) => value}>
          {(font) => (
            <Switch label={font().title} checked={chosen().includes(font().value)} onChange={(on) => turn(font().value, on)} />
          )}
        </Each>
      </View>
    </Section>
  );
}

/** The fonts that single words of the story can have, each by a name that scripts use. */
export function ScriptFonts(props: { studio: Studio; fonts: readonly Option[] }): JSX.Element {
  const { studio } = props;
  const named = () => Object.entries(studio.snapshot().theme.typography.fonts ?? {});
  const write = (fonts: [name: string, family: string][]) =>
    studio.setTheme(["typography", "fonts"], fonts.length > 0 ? Object.fromEntries(fonts) : null);
  const change = (at: number, name: string, family: string) => write(named().map((font, index) => (index === at ? [name, family] : font)));
  const free = (wanted: string) => {
    const taken = new Set(named().map(([name]) => name));
    let name = wanted;
    for (let count = 2; taken.has(name); count += 1) name = `${wanted}_${count}`;
    return name;
  };
  const rename = (at: number, wanted: string) => {
    const [before, family] = named()[at]!;
    const name = keyFor(wanted);
    if (name !== "" && name !== before) change(at, free(name), family);
  };
  return (
    <Section title={t("Fonts for single words")} hint={t("A letter in handwriting, or the voice of a machine: select words in the script, and choose one of these under “Font”.")}>
      <View class="gap-1.5">
        <Each of={named()} key={(_, index) => index}>
          {(font, index) => (
            <View class="flex-row items-center gap-1.5" role="group" accessibilityLabel={t("Font %{font}", { font: font()[0] })}>
              <TextInput class="w-40" label={t("Name of %{font}", { font: font()[0] })} value={font()[0]} onChange={(name) => rename(index(), name)} />
              <Suggest
                class="flex-1"
                label={t("Font for %{font}", { font: font()[0] })}
                options={props.fonts}
                value={font()[1]}
                onChange={(family) => family.trim() && change(index(), font()[0], family.trim())}
              />
              <IconButton size="sm" icon="close" label={t("Remove %{font}", { font: font()[0] })} onPress={() => write(named().filter((_, other) => other !== index()))} />
            </View>
          )}
        </Each>
        <Button size="sm" icon="plus" class="self-start" onPress={() => write([...named(), [free("letter"), "serif"]])}>{t("Add a font")}</Button>
      </View>
    </Section>
  );
}

const SOUNDS: { name: InterfaceSound; title: string }[] = [
  { name: "press", title: w("Pressing a button") },
  { name: "move", title: w("Coming to one") },
  { name: "open", title: w("Opening the menu") },
  { name: "close", title: w("Closing it") },
];

/** What is heard of the game's own buttons and menus. */
export function InterfaceSounds(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const key = (name: InterfaceSound) => studio.snapshot().theme.sounds?.[name] ?? null;
  const set = (name: InterfaceSound, value: string | null) => studio.setTheme(["sounds", name], value || null);
  return (
    <Section title={t("Sounds of the menus")} hint={t("Silent until you choose some. Short and soft ones wear off least. Players have a volume for them.")}>
      <View class="gap-1.5">
        <Each of={SOUNDS} key={({ name }) => name}>
          {(sound) => (
            <Field layout="row" label={t(sound().title)}>
              <View class="flex-row items-center gap-1">
                <View class="min-w-0 flex-1">
                  <AssetSelect
                    studio={studio}
                    label={t(sound().title)}
                    kind="se"
                    value={key(sound().name)}
                    placeholder={t("Silent")}
                    onChange={(value) => set(sound().name, value)}
                  />
                </View>
                <View class={key(sound().name) ? "" : "invisible"}>
                  <IconButton
                    size="sm"
                    icon="restart"
                    label={t("%{title}: silent again", { title: t(sound().title) })}
                    disabled={!key(sound().name)}
                    onPress={() => set(sound().name, null)}
                  />
                </View>
              </View>
            </Field>
          )}
        </Each>
      </View>
    </Section>
  );
}
