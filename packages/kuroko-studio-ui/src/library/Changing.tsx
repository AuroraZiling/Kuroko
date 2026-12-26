// Where a file of the game is used, and what becomes of those places when it gets another name or goes. Everything that
// changes is said before it does.

import { type JSX, Scroll, signal, Text, View } from "nsh";
import { Button as Base, Dialog as BaseDialog } from "nsh/base";
import { follow } from "kuroko-player-ui";

import { naming } from "../files";
import type { AssetPlace, AssetUses } from "../native/types";
import type { Studio } from "../studio";
import { Button, Dialog, Field, Icon, RING, TextInput } from "../ui";
import { t, tn } from "../words";
import { type FileKind, FILES, spaced } from "./items";
import type { Named } from "./shown";

/** The places that come to a file as it is now, saved or not. */
const usesOf = (studio: Studio, { kind, key }: Named): AssetUses => studio.ask<AssetUses>((project) => project.assetUses(kind, key));

/** Whether a place has the name of the file in it, so that another name can be written there. */
const says = ({ by }: AssetPlace) => by === "word";

/** Where a place is, as the writer calls it. */
function whereOf(studio: Studio, { file, line }: AssetPlace): string {
  if (file === null) return t("The player itself");
  const { scenes, characters } = studio.snapshot();
  const named =
    scenes.find((scene) => scene.file === file)?.title ??
    characters.find((card) => card.file === file)?.name ??
    ({ "kuroko.json": t("The game’s settings"), "theme.json": t("The theme") } as { [file: string]: string })[file] ??
    file;
  return `${named} · ${t("line %{line}", { line: line + 1 })}`;
}

/** What is particular about how a place comes to the file. */
function noteOf(studio: Studio, entry: Named, place: AssetPlace): string | null {
  switch (place.by) {
    case "pattern":
      return t("Perhaps: the name there has a variable in it");
    case "line":
      return t("The line finds its voice by its own id");
    case "player":
      return t("The player looks for it by this name");
    case "word":
      if (place.kind === entry.kind || !(place.kind in FILES)) return null;
      return t("As %{one}", { one: t(FILES[place.kind as FileKind].one) });
  }
}

/** The places of a file, one below the other. */
function Places(props: { studio: Studio; entry: Named; places: readonly AssetPlace[]; onOpen?: (place: AssetPlace) => void }): JSX.Element {
  const { studio } = props;
  return (
    <Each of={props.places as AssetPlace[]} key={({ kind, by, file, line, key }) => [kind, by, file, line, key].join("|")}>
      {(place) => {
        const inside = () => (
          <>
            <View class="flex-row items-baseline gap-2">
              <Text class="shrink truncate text-body font-medium text-popover-foreground">{whereOf(studio, place())}</Text>
              <If when={noteOf(studio, props.entry, place())}>{(note) => <Text class="shrink truncate text-note text-faint">{note()}</Text>}</If>
            </View>
            <If when={place().words}>{(words) => <Text class="truncate font-mono text-note text-muted-foreground">{words()}</Text>}</If>
          </>
        );
        return (
          <If when={props.onOpen !== undefined && place().file !== null} else={<View class="gap-0.5 px-2.5 py-1.5">{inside()}</View>}>
            <Base
              accessibilityLabel={t("Open %{place}", { place: whereOf(studio, place()) })}
              onPress={() => props.onOpen!(place())}
              class={`gap-0.5 rounded-(--radius-control) px-2.5 py-1.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
            >
              {inside()}
            </Base>
          </If>
        );
      }}
    </Each>
  );
}

/** What cannot be known of the places. */
function Unsure(props: { uses: AssetUses }): JSX.Element {
  return (
    <If when={props.uses.unsure}>
      <View class="flex-row items-start gap-2">
        <Icon name="info" size="sm" class="mt-0.5 tint-faint" />
        <Text class="flex-1 text-note text-pretty text-faint">{t("This game has screens of its own. They may use it as well, and nothing here can tell.")}</Text>
      </View>
    </If>
  );
}

/** The dialogs of what the library is asked. */
export function Changing(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const { asked } = studio.library;
  const close = () => asked.set(null);
  const about = (what: "uses" | "rename" | "remove") => {
    const now = asked();
    return now?.what === what ? now.entries : null;
  };
  return (
    <>
      <If when={about("uses")}>{(entries) => <Uses studio={studio} entry={entries()[0]!} onClose={close} />}</If>
      <If when={about("rename")}>{(entries) => <Renaming studio={studio} entry={entries()[0]!} onClose={close} />}</If>
      <If when={about("remove")}>{(entries) => <Removing studio={studio} entries={entries()} onClose={close} />}</If>
    </>
  );
}

/** Where one is used. A place that is pressed opens; the list it was asked from is as it was. */
function Uses(props: { studio: Studio; entry: Named; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const uses = () => usesOf(studio, props.entry);
  const name = () => spaced(props.entry.key);
  return (
    <BaseDialog
      open
      animation="fade"
      accessibilityLabel={t("Where %{name} is used", { name: name() })}
      onOpenChange={({ open }) => !open && props.onClose()}
      backdropClass="bg-veil"
      class="flex-1 items-center justify-center"
      style={{ pointerEvents: "box-none" }}
    >
      <View class="w-145 gap-4 rounded-(--radius-popup) border border-border bg-popover p-6 shadow-xl">
        <View class="gap-1">
          <Text role="header" class="text-lead font-semibold text-popover-foreground">{t("Where %{name} is used", { name: name() })}</Text>
          <Text class="truncate font-mono text-note text-faint">{uses().files[0] ?? props.entry.missing?.expected[0] ?? ""}</Text>
        </View>
        <Scroll class="-mx-2.5 max-h-90">
          <Places
            studio={studio}
            entry={props.entry}
            places={uses().places}
            onOpen={(place) => {
              props.onClose();
              studio.go(place.file!, { line: place.line, column: 0 });
            }}
          />
        </Scroll>
        <Unsure uses={uses()} />
        <View class="flex-row justify-end">
          <Button variant="ghost" onPress={props.onClose}>{t("Close")}</Button>
        </View>
      </View>
    </BaseDialog>
  );
}

/** Another name for one, wherever it is written. */
function Renaming(props: { studio: Studio; entry: Named; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const { kind, key } = props.entry;
  const text = signal(spaced(key));
  const uses = () => usesOf(studio, props.entry);
  const known = () => studio.snapshot().assets.filter((asset) => asset.kind === kind).map((asset) => asset.key);
  // A folder that the name has stays: the file goes nowhere else.
  const folder = key.includes("/") ? key.slice(0, key.lastIndexOf("/") + 1) : "";
  const named = () => naming(text(), known().map((other) => (folder !== "" && other.startsWith(folder) ? other.slice(folder.length) : other)), key.slice(folder.length));
  if (folder !== "") text.set(spaced(key.slice(folder.length)));
  const to = () => folder + named().key;
  const [found, left] = [() => uses().places.filter(says), () => uses().places.filter((place) => !says(place))];
  const same = () => to() === key;
  const problem = () => {
    if (same()) return undefined;
    if (named().trouble === "none") return t("It needs a name with letters or digits.");
    if (named().trouble === "taken") return t("Something is called %{name} already.", { name: folder + (named().there ?? named().key) });
    return undefined;
  };
  const able = () => !same() && named().trouble === null;
  const rename = () => {
    if (able() && studio.renameAsset(kind, key, to())) props.onClose();
  };
  return (
    <Dialog
      open
      wide
      title={t("Rename %{name}", { name: spaced(key) })}
      action={left().length > 0 ? t("Rename anyway") : t("Rename")}
      disabled={!able()}
      onConfirm={rename}
      onClose={props.onClose}
    >
      <View class="gap-4">
        <Field label={t("Name")} hint={same() ? undefined : t("Scripts call it %{key}.", { key: to() })} problem={problem()}>
          <TextInput autoFocus label={t("Name")} value={text()} onInput={text.set} onEnter={rename} />
        </Field>
        <Scroll class="-mx-2.5 max-h-70">
          <View class="gap-3">
            <If when={left().length > 0}>
              <View>
                <Text class="px-2.5 pb-1 text-note text-pretty text-warning">{tn(left().length, "This place does not find it by the new name:", "These places do not find it by the new name:")}</Text>
                <Places studio={studio} entry={props.entry} places={left()} />
              </View>
            </If>
            <If when={found().length > 0} else={<If when={left().length === 0}><Text class="px-2.5 text-note text-faint">{t("Nothing in the game names it.")}</Text></If>}>
              <View>
                <Text class="px-2.5 pb-1 text-note text-muted-foreground">{tn(found().length, "The name is changed at this place:", "The name is changed at these %{count} places:")}</Text>
                <Places studio={studio} entry={props.entry} places={found()} />
              </View>
            </If>
          </View>
        </Scroll>
        <Unsure uses={uses()} />
      </View>
    </Dialog>
  );
}

/** Takes files out of the game. What names them stays, and shows a placeholder. */
function Removing(props: { studio: Studio; entries: readonly Named[]; onClose: () => void }): JSX.Element {
  const { studio } = props;
  const all = () => props.entries.map((entry) => ({ entry, uses: usesOf(studio, entry) }));
  const used = () => all().filter(({ uses }) => uses.places.length > 0);
  const count = () => used().reduce((sum, { uses }) => sum + uses.places.length, 0);
  const one = () => (props.entries.length === 1 ? spaced(props.entries[0]!.key) : null);
  // Somebody else may have taken them away while they were looked at.
  follow(
    () => props.entries.every(({ file }) => !studio.snapshot().assets.some((asset) => asset.file === file)),
    (gone) => gone && props.onClose(),
  );
  return (
    <Dialog
      open
      wide
      danger
      title={one() === null ? t("Remove %{count} files?", { count: props.entries.length }) : t("Remove %{name}?", { name: one()! })}
      message={
        count() === 0
          ? t("Nothing in the game uses it. A copy stays in .cache/recovered.")
          : tn(count(), "This place shows a placeholder until there is a file again. A copy stays in .cache/recovered.", "These %{count} places show a placeholder until there is a file again. A copy stays in .cache/recovered.")
      }
      action={t("Remove")}
      onConfirm={() => {
        if (studio.removeAssets(props.entries)) props.onClose();
      }}
      onClose={props.onClose}
    >
      <View class="gap-3">
        <If when={used().length > 0}>
          <Scroll class="-mx-2.5 max-h-80">
            <View class="gap-3">
              <Each of={used()} key={({ entry }) => `${entry.kind}/${entry.key}`}>
                {(row) => (
                  <View>
                    <If when={one() === null}>
                      <Text class="px-2.5 pb-0.5 text-note font-semibold text-muted-foreground">{spaced(row().entry.key)}</Text>
                    </If>
                    <Places studio={studio} entry={row().entry} places={row().uses.places} />
                  </View>
                )}
              </Each>
            </View>
          </Scroll>
        </If>
        <If when={all()[0]}>{(first) => <Unsure uses={first().uses} />}</If>
      </View>
    </Dialog>
  );
}
