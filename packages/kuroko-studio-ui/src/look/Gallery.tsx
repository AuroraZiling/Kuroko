import { cleanup, computed, effect, type JSX, Text, View } from "nsh";

import { lookOf, spaced } from "../library/items";
import { Picture } from "../library/Lift";
import type { CgGroup, MusicInfo } from "../native/types";
import type { Studio } from "../studio";
import { Button, IconButton, Menu, MoreButton, RING, Section, Select, TextInput } from "../ui";
import { t } from "../words";

/** What players can find: `StudioProject.gallery`. */
interface Found {
  /** The event pictures that get into the gallery, in the order of the scripts. */
  pictures: { key: string; description: string | null; path: string | null }[];
  /** The music, in the order of the music room, with what the room leaves out. */
  music: { key: string; path: string | null }[];
}

/** `list` with what is at `from` at the place `to`. */
function moved<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list];
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

/** What players find in their gallery besides the scenes: pictures that share a place, and the music room. */
export function Gallery(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const found = computed(() => studio.ask<Found>((project) => project.gallery()));
  return (
    <>
      <Groups studio={studio} pictures={found().pictures} />
      <MusicRoom studio={studio} pieces={found().music} />
    </>
  );
}

function Groups(props: { studio: Studio; pictures: Found["pictures"] }): JSX.Element {
  const { studio } = props;
  const groups = () => studio.snapshot().manifest.gallery?.groups ?? [];
  // A group is there for its pictures: without any it is none.
  const write = (next: readonly CgGroup[]) => {
    const kept = next.filter(({ cgs }) => cgs.length > 0).map((group) => ({ ...group }));
    studio.setManifest(["gallery"], kept.length > 0 ? { groups: kept } : null);
  };
  const change = (at: number, to: CgGroup) => write(groups().map((group, index) => (index === at ? to : group)));
  const name = (at: number, words: string) => {
    const { title: _, ...rest } = groups()[at]!;
    change(at, words === "" ? rest : { title: words, ...rest });
  };
  const alone = () => props.pictures.filter(({ key }) => !groups().some(({ cgs }) => cgs.includes(key)));
  return (
    <Section
      title={t("Pictures that belong together")}
      hint={t("They share one place in the gallery, which says how many of them were found. Every other event picture has its own.")}
      actions={
        <Button size="sm" icon="plus" disabled={alone().length === 0} onPress={() => write([...groups(), { cgs: [alone()[0]!.key] }])}>
          {t("Add a group")}
        </Button>
      }
    >
      <If when={props.pictures.length === 0 && groups().length === 0}>
        <Text class="text-body text-muted-foreground">{t("The story shows no event picture yet.")}</Text>
      </If>
      <View class="gap-3">
        <Each of={groups() as CgGroup[]} key="index">
          {(group, index) => (
            <View class="gap-2.5 rounded-(--radius-card) border border-border bg-card p-3">
              <View class="flex-row items-center gap-1.5">
                <View class="flex-1">
                  <TextInput
                    label={t("Name of group %{index}", { index: index() + 1 })}
                    value={group().title ?? ""}
                    placeholder={t("Without a name")}
                    onChange={(words) => name(index(), words.trim())}
                  />
                </View>
                <IconButton
                  size="sm"
                  icon="close"
                  label={t("Take group %{index} apart", { index: index() + 1 })}
                  onPress={() => write(groups().filter((_, other) => other !== index()))}
                />
              </View>
              <View class="-mx-1 flex-row flex-wrap gap-1.5">
                <Each of={group().cgs} key={(key) => key}>
                  {(key, place) => {
                    const put = (cgs: string[]) => change(index(), { ...group(), cgs });
                    return (
                      <Menu
                        commands={[
                          { label: t("Show it earlier"), icon: "previous", disabled: place() === 0, run: () => put(moved(group().cgs, place(), place() - 1)) },
                          { label: t("Show it later"), icon: "next", disabled: place() === group().cgs.length - 1, run: () => put(moved(group().cgs, place(), place() + 1)) },
                          null,
                          { label: t("Take it out of the group"), icon: "close", run: () => put(group().cgs.filter((other) => other !== key())) },
                        ]}
                        trigger={
                          <View
                            role="button"
                            accessibilityLabel={t("%{key}, %{place} of %{all}", { key: spaced(key()), place: place() + 1, all: group().cgs.length })}
                            class={`w-29 gap-1 rounded-(--radius-control) p-1 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
                          >
                            <Picture layers={lookOf(studio, { kind: "cg", key: key() }).layers} icon="image" class="h-15 w-27 rounded-(--radius-control)" />
                            <Text class="truncate px-0.5 text-note text-muted-foreground">{spaced(key())}</Text>
                          </View>
                        }
                      />
                    );
                  }}
                </Each>
              </View>
              <Select
                label={t("Put a picture into group %{index}", { index: index() + 1 })}
                searchable
                placeholder={t("Put a picture into it…")}
                disabled={alone().length === 0}
                options={alone().map(({ key }) => ({ value: key, title: spaced(key) }))}
                value={null}
                onChange={(key) => key !== null && change(index(), { ...group(), cgs: [...group().cgs, key] })}
              />
            </View>
          )}
        </Each>
      </View>
    </Section>
  );
}

function MusicRoom(props: { studio: Studio; pieces: Found["music"] }): JSX.Element {
  const { studio } = props;
  const { listener } = studio;
  // It is heard where it is looked at.
  cleanup(() => listener.stop());
  effect(() => {
    if (studio.view() !== "write" || studio.section() !== "look") listener.stop();
  });
  const told = (): Readonly<Record<string, MusicInfo>> => studio.snapshot().manifest.music ?? {};
  const write = (next: Readonly<Record<string, MusicInfo>>) => {
    const kept = Object.entries(next).filter(([, info]) => Object.keys(info).length > 0);
    studio.setManifest(["music"], kept.length > 0 ? Object.fromEntries(kept.map(([key, info]) => [key, { ...info }])) : null);
  };
  const say = (key: string, what: "title" | "composer", words: string) => {
    const { [what]: _, ...rest } = told()[key] ?? {};
    write({ ...told(), [key]: words === "" ? rest : { ...rest, [what]: words } });
  };
  const leaveOut = (key: string) => write({ ...told(), [key]: { ...told()[key], hidden: true } });
  const showAgain = (key: string) => {
    const { hidden: _, ...rest } = told()[key]!;
    write({ ...told(), [key]: rest });
  };
  const shown = () => props.pieces.filter(({ key }) => !told()[key]?.hidden);
  const left = () => props.pieces.filter(({ key }) => told()[key]?.hidden);
  // Where one is moved, all of them get a place: those without one come last.
  const move = (from: number, to: number) => {
    const next = moved(shown(), from, to).map(({ key }, index): [string, MusicInfo] => [key, { ...told()[key], order: index + 1 }]);
    write({ ...told(), ...Object.fromEntries(next) });
  };
  /** What players read where nothing else is said. */
  const usual = (key: string) => (key === "title" ? studio.snapshot().manifest.title : key);
  return (
    <Section title={t("Music room")} hint={t("A page of the gallery where players listen to the music again. A piece is there once they heard it.")}>
      <If when={props.pieces.length === 0}>
        <Text class="text-body text-muted-foreground">{t("The story plays no music yet.")}</Text>
      </If>
      <View class="gap-1.5">
        <Each of={shown()} key={({ key }) => key}>
          {(piece, index) => {
            const key = () => piece().key;
            const heard = () => piece().path !== null && listener.heard() === piece().path;
            return (
              <View class="-ml-1.5 flex-row items-center gap-1.5">
                <IconButton
                  size="sm"
                  icon={heard() ? "stop" : "play"}
                  label={heard() ? t("Stop %{name}", { name: spaced(key()) }) : t("Listen to %{name}", { name: spaced(key()) })}
                  pressed={heard()}
                  disabled={piece().path === null}
                  onPress={() => piece().path !== null && listener.toggle(piece().path!)}
                />
                <View class="min-w-0 flex-3">
                  <TextInput
                    label={t("Title of %{name}", { name: spaced(key()) })}
                    value={told()[key()]?.title ?? ""}
                    placeholder={usual(key())}
                    onChange={(words) => say(key(), "title", words.trim())}
                  />
                </View>
                <View class="min-w-0 flex-2">
                  <TextInput
                    label={t("Who made %{name}", { name: spaced(key()) })}
                    value={told()[key()]?.composer ?? ""}
                    placeholder={t("Composer")}
                    onChange={(words) => say(key(), "composer", words.trim())}
                  />
                </View>
                <MoreButton
                  label={t("What to do with %{face}", { face: spaced(key()) })}
                  commands={[
                    { label: t("Move up"), icon: "previous", disabled: index() === 0, run: () => move(index(), index() - 1) },
                    { label: t("Move down"), icon: "next", disabled: index() === shown().length - 1, run: () => move(index(), index() + 1) },
                    null,
                    { label: t("Leave it out"), icon: "close", run: () => leaveOut(key()) },
                  ]}
                />
              </View>
            );
          }}
        </Each>
      </View>
      <If when={left().length > 0}>
        <View class="gap-0.5">
          <Text class="text-note font-medium text-muted-foreground">{t("Left out")}</Text>
          <Each of={left()} key={({ key }) => key}>
            {(piece) => (
              <View class="h-8 flex-row items-center gap-1.5">
                <Text class="min-w-0 flex-1 truncate text-body text-faint">{told()[piece().key]?.title ?? usual(piece().key)}</Text>
                <Button size="sm" variant="ghost" onPress={() => showAgain(piece().key)}>{t("Show it again")}</Button>
              </View>
            )}
          </Each>
        </View>
      </If>
    </Section>
  );
}
