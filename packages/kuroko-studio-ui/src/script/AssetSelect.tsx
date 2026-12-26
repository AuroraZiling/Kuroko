// What of the game a value can name: its files, and the faces of its people. All of them can be tried there.

import { type JSX, View } from "nsh";

import type { Layer } from "kuroko-player-ui";

import { Closeup } from "../library/Closeup";
import { facesOf } from "../library/commands";
import { layersOf, usualFace } from "../library/faces";
import { bringFor } from "../library/Files";
import { fileOf, HEARD } from "../library/hearing";
import { type Item, lookOf, spaced } from "../library/items";
import { Hearable, Listen } from "../library/Listen";
import { Stack } from "../library/Stack";
import { inFace, inField, othersOf } from "../library/trying";
import type { AssetKind, CharacterCard, Snapshot } from "../native/types";
import type { Studio } from "../studio";
import { IconButton, type Option, Suggest } from "../ui";
import { t } from "../words";

/** The pictures or sounds of a kind, and those the script already names. */
export function assetOptions({ assets, unresolved }: Snapshot, kind: AssetKind): Option[] {
  const there = assets.filter((asset) => asset.kind === kind);
  const missing = unresolved.filter((asset) => asset.kind === kind);
  return [
    ...there.map(({ key }) => ({ value: key, title: key, group: t("In the game") })),
    ...missing.map(({ key }) => ({ value: key, title: key, group: t("Still to be made") })),
  ];
}

export interface AssetSelectProps {
  studio: Studio;
  label: string;
  kind: AssetKind;
  value: string | null;
  placeholder?: string;
  /** The line of the script it is in: a sound is heard as that says. */
  line?: string;
  onChange: (value: string | null) => void;
}

/** A picture or a sound of the game, or a new one that is still to be made. All of them can be tried before one is chosen. */
export function AssetSelect(props: AssetSelectProps): JSX.Element {
  const { studio } = props;
  const bring = async () => {
    // What is behind everyone is a background at one line, and an event picture at the next.
    const { kind, value } = props;
    const key = await bringFor(studio, kind, value);
    if (key !== null && key !== value) props.onChange(key);
  };
  const heard = () => HEARD.includes(props.kind);
  const item = (key: string) => ({ kind: props.kind, key }) as Item;
  const now = () => (props.value === null || props.value === "" ? null : props.value);
  const show = (key: string) =>
    studio.viewer.show(item(key), () => othersOf(studio, item(now() ?? key)), "alone", inField(studio, props.kind, now(), now, props.onChange));
  return (
    <View class="flex-row items-center gap-1">
      <If when={heard() && now() !== null && fileOf(studio, item(now()!)) !== null}>
        <Listen studio={studio} item={item(now()!)} line={props.line} />
      </If>
      <If when={!heard() && now() !== null}>
        <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: spaced(now()!) })} onPress={() => show(now()!)} />
      </If>
      <Suggest
        class="flex-1"
        label={props.label}
        lead={heard() ? undefined : (option) => <Thumb layers={lookOf(studio, item(option.value)).layers} />}
        trail={(option) =>
          heard() ? (
            <Hearable studio={studio} item={item(option.value)} />
          ) : (
            <Large name={option.title} onPress={() => show(option.value)} />
          )
        }
        options={assetOptions(studio.snapshot(), props.kind)}
        value={props.value ?? ""}
        placeholder={props.placeholder}
        onChange={props.onChange}
      />
      <IconButton icon="export" label={props.value ? t("Import a file for %{key}", { key: props.value }) : t("Import a file for it")} onPress={() => void bring()} />
    </View>
  );
}

/** An option as it looks. */
export function Thumb(props: { layers: readonly Layer[]; character?: CharacterCard }): JSX.Element {
  return (
    <View class={`overflow-hidden rounded-sm bg-track ${props.character ? "size-7" : "h-5 w-8.5"}`}>
      <If when={props.layers.length > 0 ? props.character : undefined} else={<Stack layers={[...props.layers]} fit="cover" at="center" />}>
        {(character) => <Closeup character={character()} layers={[...props.layers]} />}
      </If>
    </View>
  );
}

/** Shows an option large, without choosing it. */
function Large(props: { name: string; onPress: () => void }): JSX.Element {
  return (
    <View class="opacity-0 group-focus:opacity-100 group-hover:opacity-100">
      <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: spaced(props.name) })} onPress={props.onPress} />
    </View>
  );
}

export interface ExpressionSelectProps {
  studio: Studio;
  /** An id, a name or an alias. */
  character: string | null;
  value: string | null;
  onChange: (value: string | null) => void;
}

/** One of a character's faces, or a new one that is still to be drawn. */
export function ExpressionSelect(props: ExpressionSelectProps): JSX.Element {
  const { studio } = props;
  const card = () => studio.snapshot().characters.find(({ id, name, aliases }) => [id, name, ...aliases].includes(props.character ?? ""));
  const options = () => Object.keys(card()?.expressions ?? {}).map((key) => ({ value: key, title: key }));
  const now = () => (props.value === "" ? null : props.value);
  const show = (expression: string) => {
    const who = card();
    if (who === undefined) return;
    studio.viewer.show({ kind: "character", key: who.id, expression }, () => facesOf(who), "alone", inFace(now(), now, props.onChange));
  };
  return (
    <View class="flex-row items-center gap-1">
      <If when={card()}>
        {(who) => <IconButton size="sm" icon="expand" label={t("Preview %{name}", { name: `${who().name} ${spaced(now() ?? usualFace(who()))}` })} onPress={() => show(now() ?? usualFace(who()))} />}
      </If>
      <Suggest
        class="flex-1"
        label={t("Expression")}
        lead={(option) => <Thumb character={card()} layers={layersOf(studio, card(), option.value)} />}
        trail={(option) => <Large name={option.title} onPress={() => show(option.value)} />}
        options={options()}
        value={props.value ?? ""}
        placeholder={t("as before")}
        onChange={props.onChange}
      />
    </View>
  );
}
