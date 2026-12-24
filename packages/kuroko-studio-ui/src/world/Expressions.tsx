import { type Accessor, type JSX, signal, Text, View } from "nsh";
import { Button as Base, RadioGroup } from "nsh/base";

import { keyFor, pickAsset, split } from "../files";
import { type Dress, layersOf, spriteOf } from "../library/faces";
import { FileDrop } from "../library/Files";
import type { Item } from "../library/items";
import { Lift } from "../library/Lift";
import { Stack } from "../library/Stack";
import type { CharacterCard } from "../native/types";
import { Names } from "../stage/Person";
import { PictureOption } from "../stage/PictureOption";
import type { Studio } from "../studio";
import { Button, type Commands, ContextMenu, Dialog, Field, Icon, Menu, RING, TextInput } from "../ui";
import { t } from "../words";
import type { Looking } from "./looking";

const FILES = "border-accent bg-chosen";

/** How somebody looks: one of their faces at full height, and all of them beside it. Pictures can be dropped on both. */
export function Expressions(props: { studio: Studio; character: Accessor<CharacterCard>; looking: Looking }): JSX.Element {
  const { studio, character } = props;
  const asked = signal<{ kind: "add" } | { kind: "describe" | "rename"; key: string } | null>(null);
  const words = signal("");
  const { face, dress, see, wear, stand } = props.looking;

  const path = (key: string) => ["expressions", key];
  const item = (key: string): Item => ({ kind: "character", key: character().id, expression: key });
  const take = (key: string, files: string[]) => {
    if (files[0]) studio.importExpression(character().id, key, files[0], dress());
    see(key);
  };
  /** Pictures dropped beside the faces are expressions named after their files. */
  const add = (files: string[]) => {
    for (const file of files) {
      const name = split(file).name;
      const key = keyFor(name.slice(0, name.lastIndexOf(".")));
      if (key !== "") take(key, [file]);
    }
  };
  const pick = async (key: string) => {
    const file = await pickAsset("sprite");
    if (file !== null) take(key, [file]);
  };
  const describe = (key: string) => {
    words.set(character().sprites[key]?.description ?? "");
    asked.set({ kind: "describe", key });
  };
  const rename = (key: string) => {
    words.set(key);
    asked.set({ kind: "rename", key });
  };
  const ask = () => {
    words.set("");
    asked.set({ kind: "add" });
  };
  const commands = (key: string): Commands => [
    { label: t("Put in at this line"), icon: "enter", run: () => studio.hand.put(item(key)) },
    null,
    { label: t("Import a picture…"), icon: "image", run: () => void pick(key) },
    { label: t("Describe for the artist…"), icon: "paragraph", run: () => describe(key) },
    ...(character().layers !== undefined && character().expressions[key] !== null
      ? [{ label: t("Draw it with the layers"), icon: "layers" as const, run: () => studio.stack(character().id, key) }]
      : []),
    { label: t("Rename…"), icon: "label", run: () => rename(key) },
    null,
    { label: t("Remove"), icon: "trash", danger: true, run: () => studio.setCharacter(character().id, path(key), null) },
  ];
  const confirm = () => {
    const question = asked();
    asked.set(null);
    if (question?.kind === "add") {
      const key = keyFor(words());
      if (key === "") return;
      studio.setCharacter(character().id, path(key), { placeholder: `${character().name}, ${words().trim()}` });
      see(key);
    } else if (question?.kind === "rename") {
      const key = keyFor(words());
      if (key === "" || key === question.key || !studio.rename(character().id, "expression", question.key, key)) return;
      see(key);
    } else if (question?.kind === "describe") {
      studio.setCharacter(character().id, path(question.key), { placeholder: words().trim() });
    }
  };

  return (
    <View class="@container gap-4" testID="expressions">
      <If when={(character().outfits?.length ?? 0) > 1 || (character().poses?.length ?? 0) > 1}>
        <View class="flex-row flex-wrap gap-x-8 gap-y-3">
          <Names label={t("Outfit")} names={character().outfits ?? []} value={dress().outfit ?? undefined} onChange={wear} />
          <Names label={t("Pose")} names={character().poses ?? []} value={dress().pose ?? undefined} onChange={stand} />
        </View>
      </If>
      <View class="flex-row items-start gap-6 @max-[430px]:flex-col">
        <If when={Object.keys(character().expressions).length > 0}>
          <Figure
            studio={studio}
            character={character()}
            dress={dress()}
            face={face()}
            commands={commands(face())}
            onFiles={(files) => take(face(), files)}
            onPick={() => void pick(face())}
          />
        </If>
        <FileDrop
          class="-m-2 min-w-0 flex-1 rounded-(--radius-card) border border-dashed p-1.5 @max-[430px]:w-full @max-[430px]:flex-none"
          over={FILES}
          idle="border-transparent"
          onFiles={add}
        >
          <RadioGroup accessibilityLabel={t("Expressions")} class="flex-row flex-wrap gap-1">
            <Each of={Object.keys(character().expressions)} key={(key) => key}>
              {(key) => (
                <ContextMenu commands={commands(key())}>
                  <FileDrop class="rounded-(--radius-card)" over="bg-chosen" onFiles={(files) => take(key(), files)}>
                    <Lift studio={studio} item={item(key())}>
                      <PictureOption
                        shape="portrait"
                        name={key()}
                        layers={layersOf(studio, character(), key(), dress())}
                        description={spriteOf(studio, character(), key(), dress())?.description}
                        checked={face() === key()}
                        onChoose={() => see(key())}
                      />
                    </Lift>
                  </FileDrop>
                </ContextMenu>
              )}
            </Each>
            <Base
              accessibilityLabel={t("Add an expression")}
              onPress={ask}
              class={`m-1 h-28 w-23 items-center justify-center gap-2 rounded-(--radius-control) border border-dashed border-input transition-colors duration-120 hover:border-accent hover:bg-hover active:bg-press ${RING}`}
            >
              <Icon name="plus" class="tint-faint" />
              <Text class="text-center text-note text-muted-foreground">{t("Add one, or drop pictures")}</Text>
            </Base>
          </RadioGroup>
        </FileDrop>
      </View>
      <Dialog
        open={asked() !== null}
        title={asked()?.kind === "describe" ? t("What should it show?") : asked()?.kind === "rename" ? t("Another name") : t("New expression")}
        message={
          asked()?.kind === "describe"
            ? t("The stage shows these words until there is a picture.")
            : asked()?.kind === "rename"
              ? t("Its pictures get the name too. Scripts keep the old one, and the checks list where.")
              : undefined
        }
        action={asked()?.kind === "describe" ? t("Describe") : asked()?.kind === "rename" ? t("Rename") : t("Add")}
        disabled={words().trim() === ""}
        onClose={() => asked.set(null)}
        onConfirm={confirm}
      >
        <If
          when={asked()?.kind === "describe"}
          else={
            <Field label={t("Name")} hint={t("Scripts use it after the speaker, as in **Rin** (smile): …")}>
              <TextInput label={t("Name")} autoFocus value={words()} placeholder={t("smile")} onInput={words.set} />
            </Field>
          }
        >
          <TextInput label={t("Description")} autoFocus rows={3} value={words()} onInput={words.set} />
        </If>
      </Dialog>
    </View>
  );
}

interface FigureProps {
  studio: Studio;
  character: CharacterCard;
  dress: Dress;
  face: string;
  commands: Commands;
  onFiles: (files: string[]) => void;
  onPick: () => void;
}

/** Somebody from head to foot. */
function Figure(props: FigureProps): JSX.Element {
  const { studio } = props;
  const layers = () => layersOf(studio, props.character, props.face, props.dress);
  const drawn = () => layers().length > 0;
  return (
    <View class="w-56 shrink-0 gap-2 @min-[620px]:w-72" testID="figure">
      <FileDrop
        class={`h-84 overflow-hidden rounded-(--radius-card) border @min-[620px]:h-108 ${drawn() ? "bg-muted" : "border-dashed"}`}
        over={FILES}
        idle={drawn() ? "border-border" : "border-input"}
        onFiles={props.onFiles}
      >
        <Lift
          studio={studio}
          item={{ kind: "character", key: props.character.id, expression: props.face }}
          class="flex-1 cursor-grab"
        >
          <If
            when={drawn()}
            else={
              <View class="flex-1 items-center justify-center gap-3 p-6">
                <Icon name="person" size="lg" class="tint-faint" />
                <Text class="line-clamp-6 text-center text-body text-pretty text-muted-foreground">
                  {props.character.sprites[props.face]?.description ?? t("Still to be drawn")}
                </Text>
                <Text class="text-center text-note text-faint">{t("Drop its picture here")}</Text>
              </View>
            }
          >
            <View accessibilityLabel={`${props.character.name}, ${props.face}`} role="image" class="flex-1">
              <Stack layers={layers()} fit="contain" at="bottom" />
            </View>
          </If>
        </Lift>
      </FileDrop>
      <View class="flex-row items-center gap-1.5">
        <Text class="min-w-0 flex-1 truncate px-1 text-body font-semibold text-foreground">{props.face.replaceAll("_", " ")}</Text>
        <Button size="sm" icon="image" onPress={props.onPick}>{drawn() ? t("Replace…") : t("Import…")}</Button>
        <MoreButton label={t("What to do with %{face}", { face: props.face })} commands={props.commands} />
      </View>
    </View>
  );
}

/** The button that opens the commands of one thing. */
export function MoreButton(props: { label: string; commands: Commands }): JSX.Element {
  return (
    <Menu
      align="end"
      commands={props.commands}
      trigger={
        <View
          accessibilityLabel={props.label}
          class={`size-8 items-center justify-center rounded-(--radius-control) hover:bg-hover active:bg-press ${RING}`}
        >
          <Icon name="more" />
        </View>
      }
    />
  );
}
