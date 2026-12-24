import { type Accessor, type JSX, Text, View } from "nsh";
import { FacePicture } from "kuroko-player-ui";

import { layersOf, usualFace } from "../library/faces";
import type { CharacterCard, FaceCut } from "../native/types";
import type { Studio } from "../studio";
import { Field, Slider, Tabs, TextInput } from "../ui";
import { t, told, w } from "../words";

/** Where the face of somebody who stands usually is. */
const USUAL: FaceCut = { x: 0.5, y: 0.13, size: 0.22 };
const KINDS = [
  { value: "none", label: w("None") },
  { value: "cut", label: w("Cut out") },
  { value: "own", label: w("Own pictures") },
] as const;
type Kind = (typeof KINDS)[number]["value"];

const PREVIEW = 112;
const percent = (value: number) => `${Math.round(value * 100)}%`;
const SLIDERS = [
  { key: "x", label: w("Across"), min: 0, max: 1 },
  { key: "y", label: w("Down"), min: 0, max: 1 },
  { key: "size", label: w("Size"), min: 0.05, max: 1 },
] as const;

/** A part of how somebody looks, as a square. */
export function FacePreview(props: { studio: Studio; character: CharacterCard; cut: FaceCut; label: string; children?: JSX.Element }): JSX.Element {
  /** The usual face, or the first that is drawn. */
  const layers = () => {
    const card = props.character;
    const shown = [usualFace(card), ...Object.keys(card.expressions)].map((expression) => layersOf(props.studio, card, expression));
    return shown.find((files) => files.length > 0) ?? [];
  };
  return (
    <View
      role="image"
      accessibilityLabel={props.label}
      class="items-center justify-center overflow-hidden rounded-(--radius-card) border border-border bg-track"
      style={{ width: PREVIEW, height: PREVIEW }}
    >
      <If when={layers().length > 0} else={<Text class="px-2 text-center text-note text-faint">{t("Their picture is still to be made")}</Text>}>
        <FacePicture layers={layers().map((url) => ({ url }))} cut={props.cut} size={PREVIEW} />
        {props.children}
      </If>
    </View>
  );
}

/** The face beside what somebody says: a part of how they look, or pictures that were drawn for it. */
export function FaceForm(props: { studio: Studio; character: Accessor<CharacterCard> }): JSX.Element {
  const { studio, character } = props;
  const set = (face: string | FaceCut | null) => studio.setCharacter(character().id, ["face"], face && typeof face === "object" ? { ...face } : face);
  const cut = () => {
    const { face } = character();
    return typeof face === "object" ? face : null;
  };
  const own = () => {
    const { face } = character();
    return typeof face === "string" ? face : null;
  };
  const kind = (): Kind => (cut() ? "cut" : own() !== null ? "own" : "none");
  const choose = (next: Kind) => {
    if (next === kind()) return;
    set(next === "none" ? null : next === "cut" ? USUAL : `assets/chars/${character().id}/face_{expression}.png`);
  };
  return (
    <View class="gap-3">
      <Field layout="row" label={t("Face")}>
        <View class="flex-row">
          <Tabs label={t("Face")} items={told(KINDS)} value={kind()} onChange={choose} />
        </View>
      </Field>
      <If when={cut()}>
        {(now) => (
          <View class="flex-row items-center gap-6">
            <FacePreview studio={studio} character={character()} cut={now()} label={t("The face as the dialogue box shows it")} />
            <View class="min-w-0 flex-1">
              <Each of={told(SLIDERS)} key={({ key }) => key}>
                {(slider) => (
                  <Field layout="row" label={slider().label}>
                    <Slider
                      label={t("%{label}, of the face", { label: slider().label })}
                      min={slider().min}
                      max={slider().max}
                      step={0.01}
                      format={percent}
                      value={now()[slider().key]}
                      onChange={(value) => set({ ...now(), [slider().key]: Math.round(value * 100) / 100 })}
                    />
                  </Field>
                )}
              </Each>
            </View>
          </View>
        )}
      </If>
      <If when={own() !== null}>
        <Field layout="row" label={t("Files")} hint={t("{expression} stands for the name of each expression.")}>
          <TextInput label={t("Files of the face")} mono value={own() ?? ""} onChange={(path) => path.trim() && set(path.trim())} />
        </Field>
      </If>
    </View>
  );
}
