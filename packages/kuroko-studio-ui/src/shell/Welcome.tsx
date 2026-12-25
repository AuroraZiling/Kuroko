import { cleanup, effect, type JSX, keymap, resource, Scroll, signal, Text, untracked, View, type ViewRef } from "nsh";
import { Button as Base, TitleBar } from "nsh/base";
import { revealPath } from "nsh/desktop";
import { PlayerView } from "kuroko-player-ui";
import { StudioProject } from "kuroko/studio";

import { pickFolder, split, urlOf } from "../files";
import { FileDrop } from "../library/Files";
import type { GameCover } from "../native/types";
import { forgetGame, type Recent, settings } from "../settings";
import { Button, complain, ContextMenu, Icon, IconButton, Menu, RING, Tooltip } from "../ui";
import { language, LANGUAGES, t } from "../words";
import { Cover } from "./Cover";
import { Example, EXAMPLE } from "./example";
import { NewGame } from "./NewGame";
import { PlayBar } from "./PlayBar";
import { tongues } from "./tongues";

export interface WelcomeProps {
  onOpen: (folder: string) => void;
  /** `starter`: with the finished story, and not an empty one. */
  onCreate: (folder: string, title: string, starter: boolean) => void;
}

const parentOfLatest = (): string | null => {
  const latest = settings().recents[0];
  return latest ? split(latest.folder).folder : null;
};

/** What shows while no game is open: the games of before, and the example that comes with Studio. */
export function Welcome(props: WelcomeProps): JSX.Element {
  const making = signal<{ starter: boolean } | null>(null);
  const example = new Example();
  cleanup(() => example.close());
  let played: ViewRef | undefined;
  /** Back from the example, and with `create` to a game that begins with it. */
  const leave = (create = false) => {
    example.stop();
    if (create) making.set({ starter: true });
    // It was hidden until now.
    else requestAnimationFrame(() => played?.focus());
  };
  effect(() => {
    if (example.player() !== null) cleanup(keymap.bind({ "shift+f5": () => leave() }, { scope: "window" }));
  });
  const open = async () => {
    const folder = await pickFolder(t("Open a game"), t("Open"), parentOfLatest());
    if (folder !== null) props.onOpen(folder);
  };
  const recents = () => settings().recents;
  return (
    <>
      <FileDrop
        class={example.player() === null ? "flex-1" : "hidden"}
        over="bg-chosen"
        idle="bg-panel"
        onFiles={([path]) => path !== undefined && props.onOpen(split(path).name === "kuroko.json" ? split(path).folder : path)}
      >
        <TitleBar class="h-12 flex-row items-center pl-2">
          <Menu
            commands={tongues()}
            trigger={
              <View
                accessibilityLabel={t("Studio's language")}
                class={`h-8 flex-row items-center gap-1.5 rounded-(--radius-control) px-2.5 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
              >
                <Icon name="languages" size="sm" class="tint-muted-foreground" />
                <Text class="text-body text-muted-foreground">{LANGUAGES.find(({ value }) => value === language())!.title}</Text>
                <Icon name="chevronDown" size="sm" class="tint-faint" />
              </View>
            }
          />
        </TitleBar>
        <Scroll class="flex-1">
          <View class="w-full max-w-280 gap-9 self-center px-10 pt-10 pb-12">
            <View class="flex-row items-end gap-8">
              <View class="flex-1 gap-2">
                <View>
                  {/* The mark that is beside the line on the stage, in the margin of the page as it is there. */}
                  <View class="pointer-events-none absolute inset-y-0 -left-8 justify-center">
                    <Icon name="playhead" size="lg" class="tint-accent" />
                  </View>
                  <Text role="header" class="text-title font-semibold text-foreground">Kuroko Studio</Text>
                </View>
                <Text class="text-lead text-muted-foreground">{t("Write, stage and rehearse visual novels.")}</Text>
              </View>
              <View class="flex-row gap-3">
                <Button size="lg" icon="folder" onPress={() => void open()}>{t("Open a folder")}</Button>
                <Button size="lg" variant="primary" icon="plus" onPress={() => making.set({ starter: false })}>{t("New game")}</Button>
              </View>
            </View>
            <If when={recents().length > 0}>
              <View class="gap-3">
                <Text role="header" class="text-lead font-semibold text-foreground">{t("Recent games")}</Text>
                <View class="@container">
                  <View class="-mx-2 grid grid-cols-3 gap-2 @min-[960px]:grid-cols-4">
                    <Each of={recents()} key={({ folder }) => folder}>
                      {(recent) => <Game recent={recent()} onOpen={() => props.onOpen(recent().folder)} />}
                    </Each>
                  </View>
                </View>
              </View>
            </If>
            <Sample
              example={example}
              large={recents().length === 0}
              ref={(view) => {
                played = view;
              }}
              onCreate={() => making.set({ starter: true })}
            />
            <View class="flex-row items-center gap-2">
              <Icon name="info" size="sm" class="tint-faint" />
              <Text class="flex-1 text-note text-faint">{t("A game is a folder with kuroko.json in it. Drop one on this window to open it.")}</Text>
            </View>
          </View>
        </Scroll>
        <NewGame asked={making()} near={parentOfLatest()} onClose={() => making.set(null)} onCreate={props.onCreate} />
      </FileDrop>
      <If when={example.player()}>
        {(player) => {
          const bar = () => (
            <PlayBar title={EXAMPLE} about={t("The example, just to be played. No game is made")} onStop={() => leave()}>
              <Button variant="over" size="sm" icon="plus" onPress={() => leave(true)}>{t("Create from example")}</Button>
            </PlayBar>
          );
          return (
            <View class="flex-1">
              {bar()}
              <PlayerView player={player()} bar={bar} />
            </View>
          );
        }}
      </If>
    </>
  );
}

interface SampleProps {
  example: Example;
  /** Nothing else is there yet. */
  large: boolean;
  /** The button that plays it. */
  ref: (view: ViewRef) => void;
  onCreate: () => void;
}

/** The example that comes with Studio: to be played as it is, or to begin a game with. */
function Sample(props: SampleProps): JSX.Element {
  const ref = untracked(() => props.ref);
  const cover = () => props.example.cover();
  return (
    <View role="group" accessibilityLabel={t("The example")} class="flex-row items-center gap-7 rounded-(--radius-popup) border border-border bg-card p-4">
      <View class={props.large ? "w-[46%]" : "w-56"}>
        <If when={cover()} else={<View class="aspect-video rounded-(--radius-card) bg-muted" />}>
          {(cover) => (
            <Cover
              title={EXAMPLE}
              picture={cover().picture === null ? null : urlOf(cover().picture!)}
              look={cover().look}
              class="w-full rounded-(--radius-card)"
            />
          )}
        </If>
      </View>
      <View class={`min-w-0 flex-1 pr-3 ${props.large ? "gap-6" : "gap-4"}`}>
        <View class="gap-1.5">
          <Text class="text-note font-medium text-faint">{t("The example")}</Text>
          <Text role="header" class={`font-semibold text-balance text-foreground ${props.large ? "text-heading" : "text-lead"}`}>{EXAMPLE}</Text>
          <Text class="text-body text-pretty text-muted-foreground">{t("A short, finished story with choices and two endings. Play it, or begin a game with it and change what you like.")}</Text>
        </View>
        <View class="flex-row flex-wrap gap-2">
          <Button icon="play" ref={ref} onPress={() => void props.example.start()}>{t("Play sample")}</Button>
          <Button variant="ghost" icon="plus" onPress={props.onCreate}>{t("Create from example")}</Button>
        </View>
      </View>
    </View>
  );
}

const DAY_MS = 86_400_000;
const midnight = (time: number) => new Date(time).setHours(0, 0, 0, 0);

/** How long ago a day was, in words. */
export function dayOf(time: number, now = Date.now()): string {
  const days = Math.round((midnight(now) - midnight(time)) / DAY_MS);
  if (days <= 0) return t("Today");
  if (days === 1) return t("Yesterday");
  if (days < 7) return t("%{days} days ago", { days });
  const year = new Date(time).getFullYear() === new Date(now).getFullYear() ? undefined : "numeric";
  return new Date(time).toLocaleDateString(language(), { day: "numeric", month: "long", year });
}

/** A game that was open before, by its cover. */
function Game(props: { recent: Recent; onOpen: () => void }): JSX.Element {
  const { folder } = props.recent;
  // Not read yet is `undefined`, and `null` that there is no game any more.
  const cover = resource(async () => (await StudioProject.cover(folder).catch(() => null)) as unknown as GameCover | null);
  const gone = () => cover() === null;
  const detail = () => {
    const { opened } = props.recent;
    if (gone()) return t("Its folder is not there any more");
    return [opened !== undefined && dayOf(opened), split(folder).name].filter(Boolean).join(" · ");
  };
  const forget = () => forgetGame(folder);
  return (
    <View class="group min-w-0">
      <ContextMenu
        commands={[
          { label: t("Open"), icon: "scene", disabled: gone(), run: props.onOpen },
          {
            label: t("Show in the file manager"),
            icon: "folder",
            disabled: gone(),
            run: () => void revealPath(folder).catch((error: unknown) => complain(t("The folder was not shown"), error)),
          },
          null,
          { label: t("Take off the list"), icon: "close", run: forget },
        ]}
      >
        <Base
          accessibilityLabel={t("Open %{title}", { title: props.recent.title })}
          accessibilityHint={detail()}
          disabled={gone()}
          onPress={props.onOpen}
          class={`gap-2 rounded-(--radius-popup) p-2 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          <If
            when={cover()}
            else={
              <View
                class={`aspect-video items-center justify-center rounded-(--radius-card) ${gone() ? "border border-dashed border-input" : "bg-muted"}`}
              >
                <If when={gone()}>
                  <Icon name="folder" size="lg" class="tint-faint" />
                </If>
              </View>
            }
          >
            {(cover) => (
              <Cover
                title={props.recent.title}
                picture={cover().picture === null ? null : urlOf(cover().picture!)}
                look={cover().look}
                class="w-full rounded-(--radius-card)"
              />
            )}
          </If>
          <View class="gap-0.5 px-0.5">
            <Text class={`truncate text-body font-medium ${gone() ? "text-muted-foreground" : "text-foreground"}`}>{props.recent.title}</Text>
            <Text class="truncate text-note text-faint">{detail()}</Text>
          </View>
          <Tooltip label={folder} />
        </Base>
      </ContextMenu>
      <View
        class={`absolute top-3.5 right-3.5 rounded-(--radius-control) bg-popover shadow-sm transition-opacity duration-120 ${gone() ? "" : "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100"}`}
      >
        <IconButton icon="close" size="sm" label={t("Take %{title} off the list", { title: props.recent.title })} onPress={forget} />
      </View>
    </View>
  );
}
