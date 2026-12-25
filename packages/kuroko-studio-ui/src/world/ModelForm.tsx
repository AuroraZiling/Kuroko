import { type Accessor, type JSX, signal, Text, View } from "nsh";

import { pickModel, split } from "../files";
import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import type { CharacterCard, Described, Json, ModelContent, ModelLook, ModelSlide, MotionEnd } from "../native/types";
import type { Studio } from "../studio";
import { Button, Field, Icon, IconButton, type Option, Section, Select, Slider, Tabs } from "../ui";
import { listed } from "../wording";
import { t, told, w } from "../words";
import type { Looking } from "./looking";

const FILES = "border-accent bg-chosen";

const ENDS = [
  { value: "rest", label: w("Back to rest") },
  { value: "stay", label: w("Stays") },
  { value: "repeat", label: w("Again") },
] as const;

/** What a model can do something for, and what the card calls it and one of them. */
const LOOKS = [
  { what: "expressions", title: w("Expressions"), one: w("Expression") },
  { what: "poses", title: w("Poses"), one: w("Pose") },
  { what: "outfits", title: w("Outfits"), one: w("Outfit") },
] as const;
type What = (typeof LOOKS)[number]["what"];
const wordFor = (what: What) => t(LOOKS.find((look) => look.what === what)!.one);

interface OpenedLook {
  motion: string | null;
  end: MotionEnd;
  parameters: { [name: string]: number };
  skin: string | null;
}

function opened(look: ModelLook | undefined): OpenedLook {
  const { motion, end, parameters, skin } = typeof look === "string" ? { motion: look } : (look ?? {}) as Exclude<ModelLook, string>;
  return { motion: motion ?? null, end: end ?? "rest", parameters: parameters ?? {}, skin: skin ?? null };
}

/** A look as short as a card has it; `null` for one that does nothing. */
function closed({ motion, end, parameters, skin }: OpenedLook): ModelLook | null {
  const holds = Object.keys(parameters).length > 0;
  if (motion === null && !holds && skin === null) return null;
  if (!holds && skin === null && end === "rest") return motion;
  return {
    ...(motion !== null && { motion }),
    ...(motion !== null && end !== "rest" && { end }),
    ...(holds && { parameters }),
    ...(skin !== null && { skin }),
  };
}

export interface ModelFormProps {
  studio: Studio;
  character: Accessor<CharacterCard>;
  looking: Looking;
}

/** What somebody is played with instead of pictures, and what it does when. */
export function ModelForm(props: ModelFormProps): JSX.Element {
  const { studio, character } = props;
  const about = () => studio.ask<Described | null>((project) => project.model(character().id));
  const take = ([file]: readonly string[]) => {
    if (file !== undefined) studio.takeIn(t("The model was not taken in"), (project) => project.importModel(character().id, file));
  };
  const pick = async () => {
    const file = await pickModel();
    if (file !== null) take([file]);
  };
  return (
    <Section title={t("Model")} hint={t("Somebody who moves by themselves: a model is there instead of the pictures.")}>
      <If
        when={about()}
        else={
          <FileDrop class="items-center gap-3 rounded-(--radius-card) border border-dashed px-6 py-7" over={FILES} idle="border-input" onFiles={take}>
            <Icon name="person" size="lg" class="tint-faint" />
            <Text class="max-w-100 text-center text-body text-pretty text-muted-foreground">
              {t("A model of Inochi2D breathes, blinks and talks in every game. Those of Live2D and Spine need a player that was built for them.")}
            </Text>
            <Button icon="folder" onPress={() => void pick()}>{t("Choose a model…")}</Button>
          </FileDrop>
        }
      >
        {(model) => (
          <View class="gap-4" testID="model">
            <FileDrop class="rounded-(--radius-card) border" over={FILES} idle="border-border" onFiles={take}>
              <View class="flex-row items-center gap-3 py-2 pr-2 pl-3">
                <Icon name="person" class="tint-muted-foreground" />
                <View class="min-w-0 flex-1">
                  <Text class="truncate text-body font-medium text-foreground">{split(model().file).name}</Text>
                  <Text class="truncate text-note text-faint">{model().kind ?? ""}</Text>
                </View>
                <Button size="sm" onPress={() => void pick()}>{t("Replace…")}</Button>
                <IconButton
                  icon="trash"
                  label={t("Back to pictures")}
                  onPress={() => studio.setCharacter(character().id, ["model"], null)}
                />
              </View>
            </FileDrop>
            <If when={model().problem}>
              {(problem) => (
                <View class="flex-row items-start gap-2">
                  <Icon name="warning" size="sm" class="mt-0.5 tint-warning" />
                  <Text class="min-w-0 flex-1 text-note text-pretty text-foreground">{t("It cannot be shown: %{problem}", { problem: problem() })}</Text>
                </View>
              )}
            </If>
            <If when={!model().everywhere}>
              <Text class="text-note text-pretty text-muted-foreground">
                {t("Players that were not built for %{kind} show the pictures, so keep those.", { kind: model().kind ?? "" })}
              </Text>
            </If>
            <If
              when={model().has}
              else={
                <If when={model().problem === null}>
                  <Text class="text-note text-pretty text-muted-foreground">
                    {t("This Studio was not built for it either: write what it does into the card, by the names it has in %{kind}.", { kind: model().kind ?? "" })}
                  </Text>
                </If>
              }
            >
              {(has) => <Acts {...props} has={has()} />}
            </If>
          </View>
        )}
      </If>
    </Section>
  );
}

const optionsOf = (names: readonly string[]): Option[] => names.map((value) => ({ value, title: value }));
/** What a motion is chosen by where one is not chosen by its name. */
const AS_WRITTEN = "";
const nameOf = (slide: ModelSlide) => (typeof slide === "string" ? slide : slide.parameter);

/** What the model does by itself, and for each look. */
function Acts(props: ModelFormProps & { has: ModelContent }): JSX.Element {
  const { studio, character, looking } = props;
  const card = () => character().model!;
  const set = (path: readonly string[], value: ModelLook | string | ModelSlide[] | null) =>
    studio.setCharacter(character().id, ["model", ...path], value as Json);
  const motions = (): Option[] => [
    ...props.has.motions.map(({ name, seconds }) => ({ value: name, title: `${name} · ${seconds.toFixed(1)} s`, group: t("Motions") })),
    ...props.has.expressions.map((name) => ({ value: name, title: name, group: t("Expressions of the model") })),
  ];

  /** Which look is set. The expression is the one that is seen above. */
  const about = signal<What>("expressions");
  const names = (what: What) => (what === "expressions" ? Object.keys(character().expressions) : (character()[what] ?? []));
  const looks = () => LOOKS.filter(({ what }) => names(what).length > 0);
  const what = () => (names(about()).length > 0 ? about() : "expressions");
  const name = () => (what() === "expressions" ? looking.face() : what() === "poses" ? looking.dress().pose : looking.dress().outfit) ?? "";
  const see = (name: string) => (what() === "expressions" ? looking.see(name) : what() === "poses" ? looking.stand(name) : looking.wear(name));
  const look = () => opened(card()[what()]?.[name()]);
  const change = (part: Partial<OpenedLook>) => set([what(), name()], closed({ ...look(), ...part }));
  /** Without a word of the card, an expression is the motion that is called the same. */
  const same = () => what() === "expressions" && card().expressions?.[name()] === undefined && motions().some(({ value }) => value === name());
  const hold = (parameter: string, value: number | null) => {
    const { [parameter]: _, ...others } = look().parameters;
    change({ parameters: value === null ? others : { ...look().parameters, [parameter]: value } });
  };
  const known = (parameter: string) => props.has.parameters.find((one) => one.name === parameter);
  const free = () => props.has.parameters.filter((one) => !(one.name in look().parameters));

  return (
    <View class="gap-5">
      <View class="gap-2.5">
        <If when={props.has.motions.length > 0}>
          <Field layout="row" label={t("At rest")} hint={t("It goes on with this as long as nothing else is to be done.")}>
            <Select
              label={t("Motion at rest")}
              options={motions()}
              value={card().idle ?? null}
              placeholder={t("Nothing")}
              clearable
              onChange={(motion) => set(["idle"], motion)}
            />
          </Field>
        </If>
        <Moved label={t("Mouth")} slides={card().mouth} found={props.has.mouth} has={props.has} onChange={(slides) => set(["mouth"], slides)} />
        <Moved label={t("Eyes")} slides={card().blink} found={props.has.blink} has={props.has} onChange={(slides) => set(["blink"], slides)} />
      </View>
      <View class="gap-2.5" testID="model-look">
        <View class="flex-row flex-wrap items-center gap-3">
          <Text class="text-body font-semibold text-foreground">{t("What it does")}</Text>
          <If when={looks().length > 1}>
            <View class="flex-row">
              <Tabs label={t("What it does this for")} items={told(looks().map(({ what, title }) => ({ value: what, label: title })))} value={what()} onChange={about.set} />
            </View>
          </If>
        </View>
        <Field layout="row" label={wordFor(what())}>
          <Select
            label={t("Shown look")}
            options={names(what()).map((value) => ({ value, title: spaced(value) }))}
            value={name()}
            onChange={(name) => name !== null && see(name)}
          />
        </Field>
        <If when={motions().length > 0}>
          <Field layout="row" label={t("Motion")}>
            <Select
              label={t("Motion of %{name}", { name: spaced(name()) })}
              options={motions()}
              value={look().motion}
              placeholder={same() ? t("%{name}, by its name", { name: name() }) : t("None")}
              clearable
              onChange={(motion) => change({ motion })}
            />
          </Field>
        </If>
        <If when={look().motion}>
          <Field layout="row" label={t("After it")}>
            <View class="flex-row">
              <Tabs label={t("After the motion")} items={told(ENDS)} value={look().end} onChange={(end) => change({ end })} />
            </View>
          </Field>
        </If>
        <If when={props.has.skins.length > 0}>
          <Field layout="row" label={t("Skin")}>
            <Select label={t("Skin")} options={optionsOf(props.has.skins)} value={look().skin} placeholder={t("As it is")} clearable onChange={(skin) => change({ skin })} />
          </Field>
        </If>
        <Each of={Object.keys(look().parameters)} key={(parameter) => `${what()} ${name()} ${parameter}`}>
          {(parameter) => (
            <Field layout="row" label={parameter()}>
              <View class="flex-row items-center gap-1.5">
                <View class="min-w-0 flex-1">
                  <Slider
                    label={parameter()}
                    min={known(parameter())?.least ?? 0}
                    max={known(parameter())?.most ?? 1}
                    step={stepOf(known(parameter()))}
                    format={(value) => `${Math.round(value * 100) / 100}`}
                    value={look().parameters[parameter()] ?? 0}
                    onChange={(value) => hold(parameter(), Math.round(value * 1000) / 1000)}
                  />
                </View>
                <IconButton size="sm" icon="close" label={t("No longer hold %{name}", { name: parameter() })} onPress={() => hold(parameter(), null)} />
              </View>
            </Field>
          )}
        </Each>
        <If when={free().length > 0}>
          <Field layout="row" label={t("Hold")} hint={t("A part of the model that stays like this for as long as they look so.")}>
            <Select
              label={t("Hold a part of the model")}
              options={optionsOf(free().map((one) => one.name))}
              value={null}
              placeholder={t("Choose a part…")}
              searchable
              onChange={(parameter) => parameter !== null && hold(parameter, most(known(parameter)))}
            />
          </Field>
        </If>
      </View>
    </View>
  );
}

type Range = ModelContent["parameters"][number] | undefined;
const stepOf = (range: Range) => (range === undefined ? 0.01 : (range.most - range.least) / 100 || 0.01);
/** The end that is farther from rest: what somebody who holds it wants to see. */
const most = (range: Range) => (range === undefined ? 1 : range.usual - range.least > range.most - range.usual ? range.least : range.most);

interface MovedProps {
  label: string;
  slides: ModelSlide[] | undefined;
  /** What the model says itself, or its names. */
  found: readonly string[];
  has: ModelContent;
  onChange: (slides: ModelSlide[] | null) => void;
}

/** What moves the mouth, or the eyes. */
function Moved(props: MovedProps): JSX.Element {
  const said = () => (props.slides ?? []).map(nameOf);
  const simple = () => props.slides?.length === 1 && typeof props.slides[0] === "string";
  const options = () => [
    ...(said().length > 0 && !simple() ? [{ value: AS_WRITTEN, title: listed(said()) }] : []),
    ...optionsOf(props.has.parameters.map((one) => one.name)),
  ];
  return (
    <Field layout="row" label={props.label}>
      <Select
        label={props.label}
        options={options()}
        value={said().length === 0 ? null : simple() ? said()[0]! : AS_WRITTEN}
        placeholder={props.found.length > 0 ? t("%{name}, found by itself", { name: listed(props.found) }) : t("It does not move")}
        searchable
        clearable
        onChange={(parameter) => parameter !== AS_WRITTEN && props.onChange(parameter === null ? null : [parameter])}
      />
    </Field>
  );
}
