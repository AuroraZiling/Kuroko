import { type JSX, Scroll, signal, Text, View } from "nsh";
import { RadioGroup } from "nsh/base";
import type { Backdrop, Layer, StageSnapshot } from "kuroko-player-ui";

import { keyFor } from "../files";
import { bring } from "../library/Files";
import { type Item, spaced } from "../library/items";
import { IconButton, Popover, RING, TextInput } from "../ui";
import { t, told, w } from "../words";
import { PictureOption } from "./PictureOption";
import type { Rehearsal } from "./rehearsal";
import { edge, Tag } from "./Tag";

type Kind = Backdrop["kind"];

/** The picture behind everyone: a press on it opens what it can be. */
export function Scenery(props: { rehearsal: Rehearsal; snapshot: StageSnapshot }): JSX.Element {
  const open = signal(false);
  const now = () => props.snapshot.backdrop;
  // A page of text blurs what is behind it.
  const paged = () => ["nvl", "chat"].includes(props.rehearsal.player()?.view()?.mode ?? "");
  const name = () => {
    const values = { name: now()?.key ?? t("none") };
    return now()?.kind === "cg" ? t("Event picture: %{name}", values) : t("Background: %{name}", values);
  };
  return (
    <Popover
      label={t("Background")}
      open={open()}
      align="center"
      onOpenChange={open.set}
      trigger={
        <View
          role="button"
          accessibilityLabel={name()}
          accessibilityHint={t("Changes the picture")}
          class={`group absolute inset-0 items-start rounded-(--radius-card) p-1 ${edge(open())} ${RING}`}
        >
          <If when={!paged()}>
            <Tag label={name()} held={open()} />
          </If>
        </View>
      }
    >
      <Pictures rehearsal={props.rehearsal} now={now()} />
    </Popover>
  );
}

interface Picture {
  key: string;
  layers: Layer[];
  description?: string | null;
}

const KINDS: { kind: Kind; title: string }[] = [
  { kind: "bg", title: w("Backgrounds") },
  { kind: "cg", title: w("Event pictures") },
];

/** Every picture that can be there, drawn or still to be. */
function Pictures(props: { rehearsal: Rehearsal; now: Backdrop | null }): JSX.Element {
  const { rehearsal } = props;
  const { studio } = rehearsal;
  const query = signal("");
  const wanted = () => keyFor(query());
  const all = (kind: Kind): Picture[] => {
    const { assets, unresolved } = studio.snapshot();
    const drawn = assets.filter((asset) => asset.kind === kind).map(({ key, file }) => ({ key, layers: [{ url: studio.url(file) }] }));
    const missing = unresolved
      .filter((asset) => asset.kind === kind)
      .map(({ key, description }) => ({ key, layers: [], description }));
    return [...drawn, ...missing];
  };
  const fitting = (kind: Kind): Picture[] => all(kind).filter(({ key }) => key.toLowerCase().includes(wanted()) || keyFor(key).includes(wanted()));
  /** A name that nothing has yet: the stage shows it as a storyboard until there is a picture. */
  const fresh = () => wanted() !== "" && !KINDS.some(({ kind }) => all(kind).some(({ key }) => key === wanted()));
  const shown = (kind: Kind, key: string) => props.now?.kind === kind && props.now.key === key;
  const choose = (kind: Kind, key: string) => rehearsal.backdrop(kind, key);
  /** The others are those that are listed; the one on the stage goes where a press on one of them would. */
  const preview = (kind: Kind, key: string) => {
    const now = props.now;
    const among = () => fitting(kind).map((other): Item => ({ kind, key: other.key }));
    studio.viewer.show({ kind, key }, among, "alone", {
      aim: (item) =>
        item.kind === now?.kind && item.key === now.key
          ? { does: "nothing", says: t("It is at this line already") }
          : { does: "replace", says: now === null ? t("Behind everyone, from this line on.") : t("Instead of “%{words}”, from this line on.", { words: spaced(now.key) }) },
      put: (item) => (item.kind === "bg" || item.kind === "cg") && choose(item.kind, item.key),
    });
  };
  const take = async () => {
    const placed = await bring(studio, "bg", null);
    if (placed !== null) choose("bg", placed.key);
  };
  return (
    <View class="w-95 gap-3" testID="scenery">
      <View class="flex-row items-center gap-1.5">
        <TextInput
          class="flex-1"
          label={t("Find a picture, or name a new one")}
          icon="search"
          placeholder={t("Find, or name a new one")}
          value={query()}
          onInput={query.set}
        />
        <IconButton icon="export" label={t("Import a background")} onPress={() => void take()} />
      </View>
      <Scroll class="-mx-1 max-h-72">
        <View class="gap-2 px-1 py-0.5">
          <Each of={told(KINDS)} key={({ kind }) => kind}>
            {(group) => (
              <If when={fitting(group().kind).length > 0}>
                <View class="gap-1">
                  <Text class="text-note font-medium text-muted-foreground">{group().title}</Text>
                  <RadioGroup accessibilityLabel={group().title} class="flex-row flex-wrap gap-1">
                    <Each of={fitting(group().kind)} key={({ key }) => key}>
                      {(picture) => (
                        <PictureOption
                          shape="scene"
                          name={picture().key}
                          layers={picture().layers}
                          description={picture().description}
                          checked={shown(group().kind, picture().key)}
                          first={query() === "" && shown(group().kind, picture().key)}
                          onPreview={() => preview(group().kind, picture().key)}
                          onChoose={() => choose(group().kind, picture().key)}
                        />
                      )}
                    </Each>
                  </RadioGroup>
                </View>
              </If>
            )}
          </Each>
          <If when={fresh()}>
            <RadioGroup accessibilityLabel={t("New")} class="gap-1">
              <Text class="text-note font-medium text-muted-foreground">{t("New, still to be drawn")}</Text>
              <PictureOption shape="scene" name={wanted()} layers={[]} checked={false} onChoose={() => choose("bg", wanted())} />
            </RadioGroup>
          </If>
        </View>
      </Scroll>
      <Text class="text-note text-faint">{t("From this line on.")}</Text>
    </View>
  );
}
