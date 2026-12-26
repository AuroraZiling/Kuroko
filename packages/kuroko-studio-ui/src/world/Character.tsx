import type { Accessor, JSX } from "nsh";
import { Scroll, Text, View } from "nsh";

import { keyFor } from "../files";
import { colorsOf } from "../look/colors";
import type { CharacterCard } from "../native/types";
import type { Studio } from "../studio";
import { ColorInput, Field, MoreButton, NumberInput, say, Section, Slider, Switch, Tabs, TextInput } from "../ui";
import { t } from "../words";
import { BubbleForm } from "./BubbleForm";
import { drawing } from "./drawing";
import { Expressions } from "./Expressions";
import { FaceForm } from "./FaceForm";
import { Figure } from "./Figure";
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
/** Whether two of them come to one name. */
const twice = (list: string): boolean => {
  const keys = list.split(COMMAS).map(keyFor).filter(Boolean);
  return new Set(keys).size < keys.length;
};

/** A character's card: how they look at the left, and who they are and what they are drawn with beside it. */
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
    // One that is called like another by now is not one less.
    if (gone.length > 0 && twice(list)) {
      say({ kind: "problem", title: t("Two of the names are the same"), detail: t("%{name} would be lost, so the names are as they were.", { name: listed(gone) }) });
      return;
    }
    if (gone.length === 1 && came.length === 1 && old.length === now.length && old.indexOf(gone[0]!) === now.indexOf(came[0]!)) {
      studio.rename(card.id, what, gone[0]!, came[0]!);
    } else {
      set([`${what}s`], names(list));
    }
  };
  const drawn = drawing(studio, character, look);
  return (
    <View class="@container min-h-0 flex-1">
      <View class="min-h-0 flex-1 flex-row @max-[540px]:flex-col">
        {/* It stays where it is: whatever is changed beside it is seen on it. */}
        <If when={Object.keys(character().expressions).length > 0}>
          <View class="w-58 shrink-0 py-5 pl-5 @min-[700px]:w-78 @min-[700px]:py-6 @min-[700px]:pl-6 @max-[540px]:h-80 @max-[540px]:w-full @max-[540px]:pr-5 @max-[540px]:pb-0">
            <Figure drawing={drawn} />
          </View>
        </If>
        <Scroll class="min-w-0 flex-1">
          <View class="@container w-full max-w-190 gap-9 px-5 py-5">
            <View class="gap-5">
              <View class="flex-row items-center gap-3.5">
                <View class="h-11 w-1.5 rounded-full" style={{ backgroundColor: character().theme_color }} />
                <View class="min-w-0 flex-1 gap-0.5">
                  <Text role="header" class="truncate text-title font-semibold text-foreground">{character().name}</Text>
                  <Text class="truncate text-note text-faint">{`${character().id} · ${character().file}`}</Text>
                </View>
                <MoreButton
                  label={t("What to do with %{name}", { name: character().name })}
                  commands={[
                    { label: t("Remove"), icon: "trash", danger: true, run: () => studio.remove(character().file, character().name) },
                  ]}
                />
              </View>
              <Identity studio={studio} character={character} />
            </View>

            <Section title={t("Expressions")} hint={t("Drag one into the script or onto the stage. Drop pictures on a face, or beside them to add new ones.")}>
              <Expressions drawing={drawn} />
            </Section>

            <Section
              title={t("Wardrobe")}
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

            <LayersForm studio={studio} character={character} looking={look} />

            <ModelForm studio={studio} character={character} looking={look} />

            <Section title={t("In dialogue")} hint={t("Their face in the dialogue box, while they speak. The look of the game says where, and how large.")}>
              <View class="gap-5">
                <FaceForm studio={studio} character={character} />
                <BubbleForm studio={studio} character={character} />
              </View>
            </Section>
          </View>
        </Scroll>
      </View>
    </View>
  );
}

/** Who they are, before how they are drawn. */
function Identity(props: { studio: Studio; character: Accessor<CharacterCard> }): JSX.Element {
  const { studio, character } = props;
  const set = (path: string[], value: Parameters<Studio["setCharacter"]>[2]) => studio.setCharacter(character().id, path, value);
  const percent = (value: number) => `${Math.round(value * 100)}%`;
  return (
    <View class="gap-4" testID="identity">
      <View class="grid grid-cols-2 gap-x-5 gap-y-4">
        <Field label={t("Name")}>
          <TextInput label={t("Name")} value={character().name} onChange={(value) => value.trim() && set(["name"], value.trim())} />
        </Field>
        <Field label={t("Also known as")}>
          <TextInput
            label={t("Also known as")}
            value={character().aliases.join(", ")}
            placeholder={t("With commas between")}
            onChange={(value) => set(["aliases"], value.split(COMMAS).map((name) => name.trim()).filter(Boolean))}
          />
        </Field>
      </View>
      <Field label={t("Profile")}>
        <TextInput
          label={t("Profile")}
          rows={4}
          value={character().profile}
          placeholder={t("Voice, history, secrets. Players never see it.")}
          onChange={(value) => set(["profile"], value)}
        />
      </Field>
      <View class="grid grid-cols-2 gap-x-5 gap-y-4">
        <Field label={t("Color")}>
          <ColorInput label={t("Color")} swatches={colorsOf(studio.snapshot())} value={character().theme_color} onChange={(value) => set(["theme_color"], value)} />
        </Field>
        <Field label={t("Drawn facing")}>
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
        <Field label={t("Scale")}>
          <NumberInput
            label={t("Scale")}
            min={0.05}
            max={10}
            step={0.05}
            value={character().default_scale}
            onChange={(value) => value !== null && set(["default_scale"], value)}
          />
        </Field>
        <Field label={t("Voice volume")}>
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
      </View>
      <Switch
        label={t("Every line has a voice")}
        hint={t("The checks then list the lines that are still to be recorded.")}
        checked={character().voiced ?? false}
        onChange={(voiced) => set(["voiced"], voiced ? true : null)}
      />
    </View>
  );
}
