import type { Accessor, JSX } from "nsh";
import { Text, View } from "nsh";

import { keyFor } from "../files";
import { colorsOf } from "../look/colors";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { ColorInput, Field, IconButton, MoreButton, NumberInput, Section, Sheet, Slider, Switch, Tabs, TextInput } from "../ui";
import { t } from "../words";
import { BubbleForm } from "./BubbleForm";
import { Expressions } from "./Expressions";
import { FaceForm } from "./FaceForm";
import { LayersForm } from "./LayersForm";
import { looking } from "./looking";
import { ModelForm } from "./ModelForm";

const COMMAS = /[,，、]/;
const listed = (names: readonly string[] = []) => names.join(", ");
/** The names in a list, as scripts can write them; `null` without any. */
const names = (list: string): string[] | null => {
  const keys = [...new Set(list.split(COMMAS).map(keyFor).filter(Boolean))];
  return keys.length > 0 ? keys : null;
};

/** A character's card, as a form. */
export function Character(props: { studio: Studio; character: Accessor<CharacterCard> }): JSX.Element {
  const { studio, character } = props;
  const set = (path: string[], value: Parameters<Studio["setCharacter"]>[2]) =>
    studio.setCharacter(character().id, path, value);
  const look = looking(character);
  /** One name in place of another at its place is that one, called something else. */
  const setNames = (what: "outfit" | "pose", list: string) => {
    const card = character();
    const [old, now] = [(what === "outfit" ? card.outfits : card.poses) ?? [], names(list) ?? []];
    const [gone, came] = [old.filter((name) => !now.includes(name)), now.filter((name) => !old.includes(name))];
    if (gone.length === 1 && came.length === 1 && old.length === now.length && old.indexOf(gone[0]!) === now.indexOf(came[0]!)) {
      studio.rename(card.id, what, gone[0]!, came[0]!);
    } else {
      set([`${what}s`], names(list));
    }
  };
  const percent = (value: number) => `${Math.round(value * 100)}%`;
  return (
    <Sheet>
      <View class="flex-row items-center gap-4">
        <View class="h-12 w-1.5 rounded-full" style={{ backgroundColor: character().theme_color }} />
        <View class="flex-1 gap-0.5">
          <Text role="header" class="text-title font-semibold text-foreground">{character().name}</Text>
          <Text class="text-note text-faint">{`${character().id} · ${character().file}`}</Text>
        </View>
        <IconButton icon="scene" label={t("Back to the script")} onPress={() => studio.toScript()} />
        <MoreButton
          label={t("What to do with %{name}", { name: character().name })}
          commands={[
            { label: t("Remove"), icon: "trash", danger: true, run: () => studio.remove(character().file, character().name) },
          ]}
        />
      </View>

      <Section title={t("Expressions")} hint={t("Drag one into the script or onto the stage. Drop pictures on a face, or beside them to add new ones.")}>
        <Expressions studio={studio} character={character} looking={look} />
      </Section>

      <ModelForm studio={studio} character={character} looking={look} />

      <LayersForm studio={studio} character={character} looking={look} />

      <Section
        title={t("Outfits and poses")}
        hint={t("Names, with commas between them. The first is how they come on; the script changes it. Each expression can have a picture for every one.")}
      >
        <View class="gap-2.5">
          <Field layout="row" label={t("Outfits")}>
            <TextInput label={t("Outfits")} value={listed(character().outfits)} placeholder={t("casual, uniform")} onChange={(value) => setNames("outfit", value)} />
          </Field>
          <Field layout="row" label={t("Poses")}>
            <TextInput label={t("Poses")} value={listed(character().poses)} placeholder={t("standing, arms_crossed")} onChange={(value) => setNames("pose", value)} />
          </Field>
        </View>
      </Section>

      <Section title={t("Beside the words")} hint={t("Their face in the dialogue box, while they speak. The look of the game says where, and how large.")}>
        <FaceForm studio={studio} character={character} />
      </Section>

      <Section title={t("Profile")} hint={t("Voice, history, secrets. Players never see it.")}>
        <TextInput
          label={t("Profile")}
          rows={6}
          value={character().profile}
          placeholder={t("How do they speak? What do they want?")}
          onChange={(value) => set(["profile"], value)}
        />
      </Section>

      <View class="flex-row flex-wrap gap-8">
        <View class="min-w-72 flex-1">
          <Section title={t("Name and color")}>
            <Field layout="row" label={t("Name")}>
              <TextInput label={t("Name")} value={character().name} onChange={(value) => value.trim() && set(["name"], value.trim())} />
            </Field>
            <Field layout="row" label={t("Also known as")} hint={t("Other names scripts may use, with commas between them.")}>
              <TextInput
                label={t("Also known as")}
                value={character().aliases.join(", ")}
                onChange={(value) =>
                  set(["aliases"], value.split(COMMAS).map((name) => name.trim()).filter(Boolean))
                }
              />
            </Field>
            <Field layout="row" label={t("Color")}>
              <ColorInput label={t("Color")} swatches={colorsOf(studio.snapshot())} value={character().theme_color} onChange={(value) => set(["theme_color"], value)} />
            </Field>
          </Section>
        </View>
        <View class="min-w-72 flex-1">
          <Section title={t("On stage")}>
            <Field layout="row" label={t("Drawn facing")}>
              <View class="flex-row">
                <Tabs
                  label={t("Drawn facing")}
                  value={character().facing}
                  onChange={(value) => set(["facing"], value)}
                  items={[
                    { value: "left", label: t("Left") },
                    { value: "right", label: t("Right") },
                  ]}
                />
              </View>
            </Field>
            <Field layout="row" label={t("Scale")}>
              <NumberInput
                label={t("Scale")}
                min={0.05}
                max={10}
                step={0.05}
                value={character().default_scale}
                onChange={(value) => value !== null && set(["default_scale"], value)}
              />
            </Field>
            <Field layout="row" label={t("Voice volume")}>
              <Slider
                label={t("Voice volume")}
                min={0}
                max={2}
                step={0.05}
                format={percent}
                value={character().voice_gain}
                onChange={(value) => set(["voice_gain"], value)}
              />
            </Field>
            <Switch
              label={t("Every line has a voice")}
              hint={t("The checks then list the lines that are still to be recorded.")}
              checked={character().voiced ?? false}
              onChange={(voiced) => set(["voiced"], voiced ? true : null)}
            />
            <BubbleForm studio={studio} character={character} />
          </Section>
        </View>
      </View>
    </Sheet>
  );
}
