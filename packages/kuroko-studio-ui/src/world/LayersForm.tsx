import { type Accessor, cleanup, type GestureResponderEvent, type JSX, type KeyEvent, signal, Text, View, type ViewRef } from "nsh";
import { Button as Base } from "nsh/base";
import { follow, type Layer, sizeOf } from "kuroko-player-ui";

import { pickAsset, pickDrawing, split } from "../files";
import { type Dress, spriteOf } from "../library/faces";
import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import { Picture } from "../library/Lift";
import { fitted, Stack } from "../library/Stack";
import { Later } from "../later";
import type { CharacterCard, Drawn, Naming } from "../native/types";
import type { Studio } from "../studio";
import { Button, ButtonFace, type Commands, ContextMenu, Field, Icon, IconButton, Menu, MoreButton, NumberInput, OPEN, RING, say, Section, Select, Switch } from "../ui";
import { listed, phrases } from "../wording";
import { t, tn } from "../words";
import { closed, type Look, NAMINGS, namesOf, type Opened, opened, pictureOf, reordered, shows, titleOf, varies, wordFor, wordsAbout } from "./stacking";
import type { Looking } from "./looking";

const FILES = "border-accent bg-chosen";
/** How far an arrow key moves a layer, in pixels of the picture, and with Shift. */
const [NUDGE, STRIDE] = [1, 10];
const NUDGED_MS = 400;

/** Reads a drawing: as somebody new without an `id`. Says what it made of it; whose it is. */
export function takeDrawing(studio: Studio, id: string | null, from: string): string | null {
  const drawn = studio.takeIn<Drawn>(t("The drawing was not taken in"), (project) => project.importPsd(id, from));
  if (drawn === null) return null;
  const { character, expressions, outfits = [], poses = [], gone = [], left_out: left = [] } = drawn;
  studio.onDisk([`characters/${character}.yaml`, ...drawn.files]);
  const has = [
    tn(expressions.length, "1 expression", "%{count} expressions"),
    outfits.length > 0 && tn(outfits.length, "1 outfit", "%{count} outfits"),
    poses.length > 0 && tn(poses.length, "1 pose", "%{count} poses"),
  ];
  const detail = [
    has.filter(Boolean).join(" · "),
    ...(gone.length > 0 ? [t("No longer in the file: %{names}", { names: listed(gone) })] : []),
    ...(left.length > 0 ? [t("Left out: %{names}", { names: listed(left) })] : []),
  ];
  const name = studio.character(character)?.name ?? character;
  say({ kind: "done", title: t("%{name} is drawn from %{file}", { name, file: split(from).name }), detail: detail.join("\n"), lasting: left.length > 0 });
  return character;
}

export interface LayersProps {
  studio: Studio;
  character: Accessor<CharacterCard>;
  looking: Looking;
}

/** What somebody is drawn with: pictures over each other, to be put in order and in their place. */
export function LayersForm(props: LayersProps): JSX.Element {
  const { studio, character, looking } = props;
  const layers = (): Opened[] => (character().layers ?? []).map(opened);
  /** The faces that are drawn with them. */
  const faces = () => Object.keys(character().expressions).filter((face) => character().expressions[face] === null);
  const look = (): Look => {
    const face = looking.face();
    return { expression: faces().includes(face) ? face : (faces()[0] ?? face), ...looking.dress() };
  };
  const seen = signal<number | null>(null);
  /** The place of the chosen one, from the lowest up. */
  const chosen = () => Math.min(seen() ?? layers().length - 1, layers().length - 1);
  const set = (next: readonly Opened[]) => studio.setCharacter(character().id, ["layers"], next.map(closed) as never);
  const change = (at: number, part: Partial<Opened>) => set(layers().map((layer, i) => (i === at ? { ...layer, ...part } : layer)));
  const move = (from: number, to: number) => {
    const next = reordered(layers(), from, to);
    if (next === null || from === to) return;
    seen.set(to);
    set(next);
  };

  const add = (files: readonly string[]) => {
    const drawing = files.find((file) => /\.ps[db]$/i.test(file));
    if (drawing !== undefined) return void takeDrawing(studio, character().id, drawing);
    if (files.length === 0) return;
    studio.takeIn(t("The pictures were not taken in"), (project) => project.addLayers(character().id, [...files]));
    seen.set(null);
  };
  const pick = async () => {
    const file = await pickAsset("sprite");
    if (file !== null) add([file]);
  };
  const draw = async () => {
    const file = await pickDrawing();
    if (file !== null) takeDrawing(studio, character().id, file);
  };
  const replace = async (at: number) => {
    const file = await pickAsset("sprite");
    if (file !== null) studio.takeIn(t("The picture was not taken in"), (project) => project.replaceLayer(character().id, at, { ...look() }, file));
  };
  const vary = (at: number, what: Naming, on: boolean) => {
    const by = NAMINGS.filter((naming) => (naming === what ? on : varies(layers()[at]!, naming)));
    studio.takeIn(t("The layer was not changed"), (project) => project.varyLayer(character().id, at, { ...look() }, [...by]));
  };
  const remove = (at: number) => {
    const next = layers().filter((_, i) => i !== at);
    // Whichever is the lowest now is as large as everything.
    if (next[0] !== undefined) next[0] = { ...next[0], offset: null };
    set(next);
  };

  const newer = () => studio.ask<string | null>((project) => project.newerPsd(character().id));
  const missing = () => spriteOf(studio, character(), look().expression, looking.dress())?.missing ?? [];
  const commands = (at: number): Commands => [
    { label: t("Move up"), icon: "previous", disabled: reordered(layers(), at, at + 1) === null, run: () => move(at, at + 1) },
    { label: t("Move down"), icon: "next", disabled: reordered(layers(), at, at - 1) === null, run: () => move(at, at - 1) },
    null,
    { label: t("Put another picture in its place…"), icon: "image", run: () => void replace(at) },
    null,
    { label: t("Remove"), icon: "trash", danger: true, run: () => remove(at) },
  ];
  return (
    <Section
      title={t("Layers")}
      hint={t("Pictures over each other: an expression needs only the ones that change. Drag them into order.")}
    >
      <If when={newer()}>
        {(file) => (
          <View class="flex-row items-center gap-3 rounded-(--radius-card) border border-border bg-card py-2 pr-2 pl-3">
            <Icon name="restart" size="sm" class="tint-accent" />
            <Text class="min-w-0 flex-1 text-body text-foreground">{t("%{file} was changed after its pictures were made.", { file: split(file()).name })}</Text>
            <Button size="sm" onPress={() => takeDrawing(studio, character().id, file())}>{t("Take it in again")}</Button>
          </View>
        )}
      </If>
      <If
        when={layers().length > 0}
        else={
          <FileDrop class="items-center gap-3 rounded-(--radius-card) border border-dashed px-6 py-7" over={FILES} idle="border-input" onFiles={add}>
            <Icon name="layers" size="lg" class="tint-faint" />
            <Text class="max-w-100 text-center text-body text-pretty text-muted-foreground">
              {t("Body, clothes and faces as pictures of their own. A PSD file with folders called body, outfits and faces brings all of them at once.")}
            </Text>
            <View class="flex-row flex-wrap justify-center gap-2">
              <Button icon="layers" onPress={() => void draw()}>{t("From a PSD file…")}</Button>
              <Button variant="ghost" icon="plus" onPress={() => void pick()}>{t("Add a picture…")}</Button>
            </View>
          </FileDrop>
        }
      >
        <View class="@container gap-4" testID="layers">
          <View class="flex-row items-start gap-6 @max-[430px]:flex-col">
            <View class="w-56 shrink-0 gap-2 @min-[620px]:w-72">
              <Figure
                name={character().name}
                layers={layers()}
                look={look()}
                chosen={chosen()}
                missing={missing()}
                url={(file) => studio.url(file)}
                onChoose={seen.set}
                onMove={(at, offset) => change(at, { offset })}
                onFiles={add}
              />
              <Looks character={character()} faces={faces()} look={look()} looking={looking} />
            </View>
            <View class="min-w-0 flex-1 gap-4 @max-[430px]:w-full @max-[430px]:flex-none">
              <View role="list" accessibilityLabel={t("Layers")} class="gap-0.5">
                <Each of={layers().map((_, i) => layers().length - 1 - i)} key={(at) => `${at} ${layers()[at]?.image}`}>
                  {(at) => (
                    <LayerRow
                      at={at()}
                      layer={layers()[at()]!}
                      picture={pictureOf(layers()[at()]!, look(), missing(), (file) => studio.url(file))}
                      shown={shows(layers()[at()]!, look())}
                      chosen={at() === chosen()}
                      commands={commands(at())}
                      takes={(from) => from !== at() && reordered(layers(), from, at()) !== null}
                      onChoose={() => seen.set(at())}
                      onTake={(from, over) => move(from, from < at() ? (over ? at() : at() - 1) : over ? at() + 1 : at())}
                    />
                  )}
                </Each>
              </View>
              <View class="flex-row flex-wrap gap-1.5">
                <Button size="sm" icon="plus" onPress={() => void pick()}>{t("Add a picture…")}</Button>
                <Button size="sm" icon="layers" onPress={() => void draw()}>{t("From a PSD file…")}</Button>
              </View>
            </View>
          </View>
          <If when={layers()[chosen()]}>
            {(layer) => (
              <LayerForm
                character={character()}
                layer={layer()}
                lowest={chosen() === 0}
                onChange={(part) => change(chosen(), part)}
                onVary={(what, on) => vary(chosen(), what, on)}
                onReplace={() => void replace(chosen())}
              />
            )}
          </If>
          <If when={!faces().includes(looking.face()) && looking.face() in character().expressions}>
            <View class="flex-row items-center gap-3">
              <Text class="text-note text-muted-foreground">
                {t("%{name} is not drawn with the layers.", { name: spaced(looking.face()) })}
              </Text>
              <Button size="sm" onPress={() => studio.stack(character().id, looking.face())}>{t("Draw it with them")}</Button>
            </View>
          </If>
        </View>
      </If>
    </Section>
  );
}

/** Which of their looks is shown. */
function Looks(props: { character: CharacterCard; faces: readonly string[]; look: Look; looking: Looking }): JSX.Element {
  const options = (names: readonly string[]) => names.map((value) => ({ value, title: spaced(value) }));
  const chosen = (what: Naming) => (what === "expression" ? props.look.expression : (props.look[what] ?? null));
  const choose = (what: Naming, name: string) =>
    what === "expression" ? props.looking.see(name) : what === "outfit" ? props.looking.wear(name) : props.looking.stand(name);
  return (
    <View class="gap-1.5">
      <Each of={NAMINGS} key={(what) => what}>
        {(what) => (
          <If when={(what() === "expression" ? props.faces : namesOf(props.character, what())).length > 1}>
            <Select
              label={t("Shown %{what}", { what: wordFor(what()) })}
              options={options(what() === "expression" ? props.faces : namesOf(props.character, what()))}
              value={chosen(what())}
              onChange={(name) => name !== null && choose(what(), name)}
            />
          </If>
        )}
      </Each>
    </View>
  );
}

interface LayerRowProps {
  at: number;
  layer: Opened;
  picture: Layer | null;
  /** Whether it is there in the look that is shown. */
  shown: boolean;
  chosen: boolean;
  commands: Commands;
  takes: (from: number) => boolean;
  onChoose: () => void;
  /** Hears which one was dropped, and whether over this one. */
  onTake: (from: number, over: boolean) => void;
}

function LayerRow(props: LayerRowProps): JSX.Element {
  const line = signal<"over" | "under" | null>(null);
  const title = () => titleOf(props.layer);
  const about = () => wordsAbout(props.layer);
  return (
    <ContextMenu commands={props.commands}>
      <View
        dragValue={props.at}
        dragPreview={<Text class="rounded-(--radius-control) border border-border bg-popover px-3 py-1.5 text-body text-popover-foreground shadow-md">{title()}</Text>}
        canDrop={(from) => typeof from === "number" && props.takes(from)}
        onDragOver={({ y, height }) => line.set(y < height / 2 ? "over" : "under")}
        onDragLeave={() => line.set(null)}
        onDrop={({ value, y, height }) => {
          line.set(null);
          props.onTake(value as number, y < height / 2);
        }}
        class={`flex-row items-center rounded-(--radius-control) pr-1 transition-colors duration-120 data-dragging:opacity-40 ${props.chosen ? OPEN : "border border-transparent hover:bg-hover"}`}
      >
        <Base
          accessibilityLabel={phrases([title(), about(), props.picture === null && t("still to be drawn")])}
          accessibilityState={{ selected: props.chosen }}
          onPress={props.onChoose}
          class={`h-12 min-w-0 flex-1 flex-row items-center gap-2.5 rounded-(--radius-control) pl-1.5 active:bg-press ${RING} ${props.shown ? "" : "opacity-55"}`}
        >
          <Picture whole layers={props.picture === null ? [] : [{ url: props.picture.url }]} icon="image" class="size-9 rounded-(--radius-control)" />
          <View class="min-w-0 flex-1">
            <Text class={`truncate text-body text-foreground ${props.chosen ? "font-medium" : ""}`}>{title()}</Text>
            <If when={about()}>{(words) => <Text class="truncate text-note text-faint">{words()}</Text>}</If>
          </View>
        </Base>
        <MoreButton label={t("What to do with %{name}", { name: title() })} commands={props.commands} />
        <If when={line()}>
          {(at) => <View class={`pointer-events-none absolute right-0 left-0 h-0.5 rounded-full bg-accent ${at() === "over" ? "-top-0.5" : "-bottom-0.5"}`} />}
        </If>
      </View>
    </ContextMenu>
  );
}

interface LayerFormProps {
  character: CharacterCard;
  layer: Opened;
  lowest: boolean;
  onChange: (part: Partial<Opened>) => void;
  onVary: (what: Naming, on: boolean) => void;
  onReplace: () => void;
}

/** What the card says about a layer. */
function LayerForm(props: LayerFormProps): JSX.Element {
  const kinds = () => NAMINGS.filter((what) => namesOf(props.character, what).length > 1);
  const place = (at: 0 | 1, value: number | null) => {
    if (value === null) return;
    const [x, y] = props.layer.offset ?? [0, 0];
    props.onChange({ offset: at === 0 ? [Math.round(value), y] : [x, Math.round(value)] });
  };
  const toggle = (what: Naming, name: string) => {
    const now = props.layer.when[what];
    const next = now.includes(name) ? now.filter((other) => other !== name) : namesOf(props.character, what).filter((other) => other === name || now.includes(other));
    props.onChange({ when: { ...props.layer.when, [what]: next } });
  };
  return (
    <View class="gap-2">
      <Text class="text-body font-semibold text-foreground">{titleOf(props.layer)}</Text>
      <Field
        layout="row"
        label={t("Place")}
        hint={
          props.lowest
            ? t("The lowest layer is as large as the whole figure. The others have their places on it.")
            : props.layer.offset === null
              ? t("It covers the whole figure. Give it a place if its picture is smaller.")
              : t("From the left and the top, in pixels of the lowest layer.")
        }
      >
        <If when={!props.lowest} else={<Text class="py-2 text-body text-muted-foreground">{t("Everywhere")}</Text>}>
          <View class="flex-row items-center gap-2">
            <NumberInput label={t("From the left")} class="w-24" placeholder="0" value={props.layer.offset?.[0] ?? null} onChange={(value) => place(0, value)} />
            <NumberInput label={t("From the top")} class="w-24" placeholder="0" value={props.layer.offset?.[1] ?? null} onChange={(value) => place(1, value)} />
            <If when={props.layer.offset}>
              <IconButton size="sm" icon="fit" label={t("Cover the whole figure")} onPress={() => props.onChange({ offset: null })} />
            </If>
          </View>
        </If>
      </Field>
      <Each of={kinds()} key={(what) => what}>
        {(what) => (
          <>
            <Field layout="row" label={what() === "expression" ? t("Expressions") : what() === "outfit" ? t("Outfits") : t("Poses")}>
              <View class="flex-row items-center">
                <Menu
                  align="start"
                  commands={[
                    { label: t("Always there"), checked: props.layer.when[what()].length === 0, run: () => props.onChange({ when: { ...props.layer.when, [what()]: [] } }) },
                    null,
                    ...namesOf(props.character, what()).map((name) => ({
                      label: spaced(name),
                      checked: props.layer.when[what()].includes(name),
                      run: () => toggle(what(), name),
                    })),
                  ]}
                  trigger={
                    <View role="button" accessibilityLabel={t("The %{what} it is there with", { what: wordFor(what()) })} class={`rounded-(--radius-control) ${RING}`}>
                      <ButtonFace size="sm">
                        {props.layer.when[what()].length === 0 ? t("Always there") : t("Only with %{names}", { names: listed(props.layer.when[what()].map(spaced)) })}
                      </ButtonFace>
                    </View>
                  }
                />
              </View>
            </Field>
            <Switch
              label={what() === "expression" ? t("A picture for each expression") : what() === "outfit" ? t("A picture for each outfit") : t("A picture for each pose")}
              checked={varies(props.layer, what())}
              onChange={(on) => props.onVary(what(), on)}
            />
          </>
        )}
      </Each>
      <Button class="self-start" size="sm" icon="image" onPress={props.onReplace}>{t("Put another picture in its place…")}</Button>
    </View>
  );
}

interface FigureProps {
  name: string;
  layers: readonly Opened[];
  look: Look & Dress;
  chosen: number;
  missing: readonly string[];
  url: (file: string) => string;
  onChoose: (at: number) => void;
  onMove: (at: number, offset: [number, number]) => void;
  onFiles: (files: string[]) => void;
}

/** The layers over each other, with the chosen one in a frame to be moved by. */
function Figure(props: FigureProps): JSX.Element {
  const around = signal<{ width: number; height: number } | null>(null);
  /** Where the chosen one is while it is moved. */
  const held = signal<[number, number] | null>(null);
  const pictures = () =>
    props.layers.flatMap((layer, at) => {
      if (!shows(layer, props.look)) return [];
      const picture = pictureOf(layer, props.look, props.missing, props.url);
      if (picture === null) return [];
      return [{ at, picture: at === props.chosen && held() !== null ? { ...picture, offset: held() } : picture }];
    });
  /** How many points a pixel of the pictures takes, and where the figure is. */
  const frame = () => {
    const [box, whole] = [around(), sizeOf(pictures()[0]?.picture.url ?? "")];
    if (box === null || whole === null) return null;
    const { left, top, width } = fitted(whole, box, { fit: "contain", at: "bottom" });
    return { left, top, whole, scale: width / whole.width };
  };
  const boxOf = ({ url, offset }: Layer) => {
    const on = frame();
    const own = offset ? sizeOf(url) : (on?.whole ?? null);
    if (on === null || own === null) return null;
    const [x, y] = offset ?? [0, 0];
    return { left: on.left + x * on.scale, top: on.top + y * on.scale, width: own.width * on.scale, height: own.height * on.scale };
  };
  const chosen = () => pictures().find(({ at }) => at === props.chosen);

  let grip: ViewRef | undefined;
  let from = { pageX: 0, pageY: 0, x: 0, y: 0 };
  const start = () => chosen()?.picture.offset ?? ([0, 0] as const);
  const lift = ({ pageX, pageY }: GestureResponderEvent) => {
    steps.now();
    const [x, y] = start();
    from = { pageX, pageY, x, y };
    grip?.focus();
    return true;
  };
  const drag = ({ pageX, pageY }: GestureResponderEvent) => {
    const scale = frame()?.scale ?? 1;
    held.set([Math.round(from.x + (pageX - from.pageX) / scale), Math.round(from.y + (pageY - from.pageY) / scale)]);
  };
  const drop = () => {
    const to = held();
    if (to !== null && (to[0] !== from.x || to[1] !== from.y)) props.onMove(props.chosen, to);
    held.set(null);
  };
  const steps = new Later(NUDGED_MS);
  cleanup(() => steps.now());
  follow(
    () => props.chosen,
    () => steps.now(),
  );
  const nudge = (event: KeyEvent) => {
    const by = event.modifiers.shift ? STRIDE : NUDGE;
    const ways: { [key: string]: [number, number] } = { ArrowLeft: [-by, 0], ArrowRight: [by, 0], ArrowUp: [0, -by], ArrowDown: [0, by] };
    const [step, at] = [ways[event.key], props.chosen];
    if (step === undefined || at === 0) return;
    const [x, y] = held() ?? start();
    const to: [number, number] = [x + step[0], y + step[1]];
    held.set(to);
    // It is this layer that was moved, and not the one that is chosen by then.
    steps.put(() => {
      held.set(null);
      props.onMove(at, to);
    });
  };
  return (
    <FileDrop class="h-84 overflow-hidden rounded-(--radius-card) border bg-muted @min-[620px]:h-108" over={FILES} idle="border-border" onFiles={props.onFiles}>
      <View
        class="flex-1"
        role="image"
        accessibilityLabel={t("%{name} in layers", { name: props.name })}
        onLayout={({ bounds }) => around.set({ width: bounds.size.width, height: bounds.size.height })}
      >
        <Stack layers={pictures().map(({ picture }) => picture)} fit="contain" at="bottom" />
        {/* Whichever is over the others is the one that is meant. */}
        <Each of={pictures().filter(({ at, picture }) => at !== props.chosen && picture.offset)} key={({ at }) => at}>
          {(one) => (
            <If when={boxOf(one().picture)}>
              {(box) => <View accessibilityElementsHidden onPress={() => props.onChoose(one().at)} class="absolute rounded-sm border border-transparent hover:border-accent/60" style={box()} />}
            </If>
          )}
        </Each>
        <If when={chosen() && boxOf(chosen()!.picture)}>
          {(box) => (
            <If when={props.chosen > 0} else={<View class="pointer-events-none absolute rounded-sm border border-accent" style={box()} />}>
              <View
                ref={(view) => {
                  grip = view;
                }}
                focusable
                role="button"
                accessibilityLabel={t("Move %{name}", { name: titleOf(props.layers[props.chosen]!) })}
                accessibilityHint={t("Drag it, or press the arrow keys")}
                class={`absolute rounded-sm border border-accent ${held() === null ? "cursor-grab" : "cursor-grabbing"} ${RING}`}
                style={box()}
                onStartShouldSetResponder={() => true}
                onResponderTerminationRequest={() => false}
                onResponderGrant={lift}
                onResponderMove={drag}
                onResponderRelease={drop}
                onResponderTerminate={() => held.set(null)}
                onKeyDown={nudge}
                onBlur={() => steps.now()}
              />
            </If>
          )}
        </If>
      </View>
    </FileDrop>
  );
}
