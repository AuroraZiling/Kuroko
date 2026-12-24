import type { Accessor, JSX } from "nsh";
import { Text, View } from "nsh";

import { keyFor } from "../files";
import { colorsOf } from "../look/colors";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { ColorInput, Field, IconButton, NumberInput, Section, Sheet, Slider, Switch, Tabs, TextInput } from "../ui";
import { BubbleForm } from "./BubbleForm";
import { Expressions, MoreButton } from "./Expressions";
import { FaceForm } from "./FaceForm";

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
  const percent = (value: number) => `${Math.round(value * 100)}%`;
  return (
    <Sheet>
      <View class="flex-row items-center gap-4">
        <View class="h-12 w-1.5 rounded-full" style={{ backgroundColor: character().theme_color }} />
        <View class="flex-1 gap-0.5">
          <Text role="header" class="text-title font-semibold text-foreground">{character().name}</Text>
          <Text class="text-note text-faint">{`${character().id} · ${character().file}`}</Text>
        </View>
        <IconButton icon="scene" label="Back to the script" onPress={() => studio.toScript()} />
        <MoreButton
          label={`What to do with ${character().name}`}
          commands={[
            { label: "Remove", icon: "trash", danger: true, run: () => studio.remove(character().file, character().name) },
          ]}
        />
      </View>

      <Section title="Expressions" hint="Drag one into the script or onto the stage. Drop pictures on a face, or beside them to add new ones.">
        <Expressions studio={studio} character={character} />
      </Section>

      <Section
        title="Outfits and poses"
        hint="Names, with commas between them. The first is how they come on; the script changes it. Each expression can have a picture for every one."
      >
        <View class="gap-2.5">
          <Field layout="row" label="Outfits">
            <TextInput label="Outfits" value={listed(character().outfits)} placeholder="casual, uniform" onChange={(value) => set(["outfits"], names(value))} />
          </Field>
          <Field layout="row" label="Poses">
            <TextInput label="Poses" value={listed(character().poses)} placeholder="standing, arms_crossed" onChange={(value) => set(["poses"], names(value))} />
          </Field>
        </View>
      </Section>

      <Section title="Beside the words" hint="Their face in the dialogue box, while they speak. The look of the game says where, and how large.">
        <FaceForm studio={studio} character={character} />
      </Section>

      <Section title="Profile" hint="Voice, history, secrets. Players never see it.">
        <TextInput
          label="Profile"
          rows={6}
          value={character().profile}
          placeholder="How do they speak? What do they want?"
          onChange={(value) => set(["profile"], value)}
        />
      </Section>

      <View class="flex-row flex-wrap gap-8">
        <View class="min-w-72 flex-1">
          <Section title="Name and color">
            <Field layout="row" label="Name">
              <TextInput label="Name" value={character().name} onChange={(value) => value.trim() && set(["name"], value.trim())} />
            </Field>
            <Field layout="row" label="Also known as" hint="Other names scripts may use, with commas between them.">
              <TextInput
                label="Also known as"
                value={character().aliases.join(", ")}
                onChange={(value) =>
                  set(["aliases"], value.split(COMMAS).map((name) => name.trim()).filter(Boolean))
                }
              />
            </Field>
            <Field layout="row" label="Color">
              <ColorInput label="Color" swatches={colorsOf(studio.snapshot())} value={character().theme_color} onChange={(value) => set(["theme_color"], value)} />
            </Field>
          </Section>
        </View>
        <View class="min-w-72 flex-1">
          <Section title="On stage">
            <Field layout="row" label="Drawn facing">
              <View class="flex-row">
                <Tabs
                  label="Drawn facing"
                  value={character().facing}
                  onChange={(value) => set(["facing"], value)}
                  items={[
                    { value: "left", label: "Left" },
                    { value: "right", label: "Right" },
                  ]}
                />
              </View>
            </Field>
            <Field layout="row" label="Scale">
              <NumberInput
                label="Scale"
                min={0.05}
                max={10}
                step={0.05}
                value={character().default_scale}
                onChange={(value) => value !== null && set(["default_scale"], value)}
              />
            </Field>
            <Field layout="row" label="Voice volume">
              <Slider
                label="Voice volume"
                min={0}
                max={2}
                step={0.05}
                format={percent}
                value={character().voice_gain}
                onChange={(value) => set(["voice_gain"], value)}
              />
            </Field>
            <Switch
              label="Every line has a voice"
              hint="The checks then list the lines that are still to be recorded."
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
