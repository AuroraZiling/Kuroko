import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";
import type { CharacterSnapshot } from "kuroko-player-ui";

import { directiveName } from "../script/directives";
import { characterOf } from "../script/glance";
import { layersOf } from "../library/faces";
import { spaced } from "../library/items";
import { Picture } from "../library/Lift";
import { AssetSelect } from "../script/AssetSelect";
import { OneValue } from "../script/CardForm";
import { kindOf } from "../script/Details";
import { Folded } from "../script/Folded";
import { change, lastAbove, passage } from "../script/passage";
import type { Studio } from "../studio";
import { Field, type Option, RING, Select, Tooltip } from "../ui";
import { listed, pair } from "../wording";
import { t } from "../words";
import type { Rehearsal } from "./rehearsal";
import { PLACES } from "./space";

/** A name for a place that has none in the script. */
const ELSEWHERE = "elsewhere";
const round = (part: number) => Math.round(part * 100) / 100;

/** One of the script's places, where somebody stands on it. */
const placeOf = ({ x, y }: CharacterSnapshot) => (y === 1 ? PLACES.find((place) => place.x === x) : undefined);

/**
 * The beat on the stage at a glance, whatever the caret is in: who speaks, who stands where and with which face, and the
 * picture behind them. What is chosen here holds from this line on. What the form of the passage has is not here again.
 */
export function Now(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const scene = () => rehearsal.scene();
  const beat = () => rehearsal.player()?.view()?.beat ?? null;
  const block = () => passage(studio)?.block;
  const kind = () => kindOf(passage(studio));
  /** The form of a line says who speaks already, that of an option that the player chooses. */
  const formed = () => kind() === "line" || kind() === "option";
  /** Whoever the form of the line has with their expression. */
  const speaker = () => (kind() === "line" ? characterOf(studio, String(block()?.content?.[0]?.attrs?.["speaker"] ?? ""))?.id : undefined);
  /** The form is that of a picture behind everyone. */
  const pictured = () => kind() === "card" && ["bg", "cg"].includes(directiveName(String(block()?.attrs?.["source"] ?? "")));
  /** What is at the caret has a form of its own: that comes first. */
  const beside = () => kind() !== null;
  const nobody = () => scene()?.characters.length === 0;
  const glance = () => {
    const { characters = [], backdrop } = scene() ?? {};
    const people = characters.map((character) => {
      const place = placeOf(character);
      return place === undefined ? character.name : pair(character.name, t(place.name));
    });
    return [listed(people) || t("Nobody is there"), !pictured() && backdrop && spaced(backdrop.key)].filter(Boolean).join(" · ");
  };
  const speaks = () => {
    const now = beat();
    switch (now?.type) {
      case "line":
        return now.speaker?.name ?? t("Narration");
      case "choice":
        return t("The player chooses");
      case "ended":
        return t("The story ends here");
      case "video":
        return t("A video plays");
      case "wait":
        return t("A pause");
      case "call":
        return t("A screen of the game's own");
      default:
        return null;
    }
  };
  const voice = () => {
    const now = beat();
    return now?.type === "line" ? now.voice : null;
  };
  /** The directive that brought the picture on, where it is in this part of the scene. */
  const brought = () => {
    const shown = scene()?.backdrop;
    if (!shown) return null;
    const at = lastAbove(studio, [shown.kind]);
    return at !== null && at.key === shown.key ? at : null;
  };
  return (
    <If
      when={rehearsal.beat() !== null && scene() !== null}
      else={<Text class="text-note text-pretty text-faint">{t("Once somebody says or tells something here, this shows who is on the stage and what is behind them.")}</Text>}
    >
      <Folded
        id={beside() ? "stage:beside" : "stage"}
        size="lg"
        icon="screen"
        title={t("On the stage")}
        usual={!beside()}
        says={glance()}
        about={t("From this line on.")}
      >
        <If when={!formed()}>
          <Field layout="row" label={t("Speaker")}>
            <View class="min-h-9 justify-center gap-0.5">
              <View class="flex-row flex-wrap items-baseline gap-x-2">
                <Text class="text-body text-foreground">{speaks() ?? ""}</Text>
                <If when={nobody()}>
                  <Text class="text-note text-faint">{t("Nobody is there")}</Text>
                </If>
              </View>
              <If when={voice()}>{(voice) => <Text class="truncate text-note text-faint">{t("Voice: %{key}", { key: voice().key })}</Text>}</If>
            </View>
          </Field>
        </If>
        <If when={formed() || !nobody()}>
          <Field layout="row" label={t("People")}>
            <View class="gap-1">
              <Each of={scene()?.characters ?? []} key={({ id }) => id}>
                {(character) => (
                  <Standing studio={studio} rehearsal={rehearsal} character={character()} faced={character().speaking && character().id === speaker()} />
                )}
              </Each>
              <If when={nobody()}>
                <View class="min-h-9 justify-center">
                  <Text class="text-body text-faint">{t("Nobody is there")}</Text>
                </View>
              </If>
            </View>
          </Field>
        </If>
        <If when={!pictured()}>
          <Field layout="row" label={scene()?.backdrop?.kind === "cg" ? t("Event picture") : t("Background")}>
            <AssetSelect
              studio={studio}
              label={t("Picture behind everyone")}
              kind={scene()?.backdrop?.kind ?? "bg"}
              value={scene()?.backdrop?.key ?? null}
              placeholder={t("none")}
              onChange={(key) => key !== null && key.trim() !== "" && rehearsal.backdrop(scene()?.backdrop?.kind ?? "bg", key.trim())}
            />
          </Field>
        </If>
        <If when={pictured() ? null : brought()}>
          {(at) => (
            <OneValue
              studio={studio}
              name="transition"
              source={String(at().block.attrs?.["source"] ?? "")}
              onChange={(source) => change(studio, at(), { source })}
            />
          )}
        </If>
      </Folded>
    </If>
  );
}

interface StandingProps {
  studio: Studio;
  rehearsal: Rehearsal;
  character: CharacterSnapshot;
  /** The form of their line has their expression. */
  faced: boolean;
}

/** Somebody on the stage: their face, and where they stand. */
function Standing(props: StandingProps): JSX.Element {
  const { studio, rehearsal } = props;
  const card = () => studio.character(props.character.id);
  const faces = (): Option[] => {
    const known = Object.keys(card()?.sprites ?? {});
    const now = props.character.expression;
    return (known.includes(now) ? known : [...known, now]).map((value) => ({ value, title: spaced(value) }));
  };
  const place = () => placeOf(props.character);
  const places = (): Option[] => [
    ...PLACES.map(({ name }) => ({ value: name, title: t(name) })),
    ...(place() === undefined ? [{ value: ELSEWHERE, title: `${round(props.character.x)}, ${round(props.character.y)}` }] : []),
  ];
  const dress = () => ({ outfit: props.character.outfit, pose: props.character.pose });
  return (
    <View class="@container">
      <View class="flex-row flex-wrap items-center gap-1.5">
        <Base
          accessibilityLabel={t("Open %{name}'s card", { name: props.character.name })}
          onPress={() => studio.openPerson(props.character.id)}
          class={`h-9 w-full min-w-0 flex-row items-center gap-2 rounded-(--radius-control) pr-1 @min-[300px]:w-auto @min-[300px]:flex-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <Picture
            face
            layers={layersOf(studio, card(), props.character.expression, dress())}
            icon="person"
            class="size-8 rounded-(--radius-control)"
          />
          <Text class={`min-w-0 flex-1 truncate text-body text-foreground ${props.character.speaking ? "font-semibold" : ""}`}>{props.character.name}</Text>
          <Tooltip label={t("Open %{name}'s card", { name: props.character.name })} placement="top" />
        </Base>
        <If when={!props.faced}>
          <Select
            class="flex-1 @min-[300px]:w-28 @min-[300px]:flex-none @min-[380px]:w-34"
            label={t("%{name}: expression", { name: props.character.name })}
            options={faces()}
            value={props.character.expression}
            onChange={(face) => face !== null && rehearsal.express(props.character.id, face)}
          />
        </If>
        <Select
          class="flex-1 @min-[300px]:w-28 @min-[300px]:flex-none @min-[380px]:w-34"
          label={t("%{name}: place", { name: props.character.name })}
          options={places()}
          value={place()?.name ?? ELSEWHERE}
          onChange={(name) => {
            const slot = PLACES.find((other) => other.name === name);
            if (slot) rehearsal.put(props.character.id, slot.x, 1);
          }}
        />
      </View>
    </View>
  );
}
