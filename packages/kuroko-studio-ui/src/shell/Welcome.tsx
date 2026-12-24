import { type JSX, resource, Scroll, signal, Text, View } from "nsh";
import { Button as Base, TitleBar } from "nsh/base";
import { revealPath } from "nsh/desktop";
import { StudioProject } from "kuroko/studio";

import { pickFolder, split, urlOf } from "../files";
import { FileDrop } from "../library/Files";
import type { GameCover } from "../native/types";
import { forgetGame, type Recent, settings } from "../settings";
import { Button, complain, ContextMenu, Icon, IconButton, type IconName, Menu, RING, Tooltip } from "../ui";
import { language, LANGUAGES, t } from "../words";
import { Cover } from "./Cover";
import { NewGame } from "./NewGame";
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

/** What shows while no game is open: the games of before, or else the ways to a first one. */
export function Welcome(props: WelcomeProps): JSX.Element {
  const making = signal<{ starter: boolean } | null>(null);
  const open = async () => {
    const folder = await pickFolder(t("Open a game"), t("Open"), parentOfLatest());
    if (folder !== null) props.onOpen(folder);
  };
  const recents = () => settings().recents;
  return (
    <FileDrop
      class="flex-1"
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
        <View class="w-full max-w-280 gap-10 self-center px-10 pt-14 pb-12">
          <View class="flex-row items-end gap-8">
            <View class="flex-1 gap-2">
              <View accessibilityElementsHidden class="mb-3 h-1.5 w-24 flex-row overflow-hidden rounded-full">
                <View class="flex-1 bg-foreground" />
                <View class="flex-1 bg-success" />
                <View class="flex-1 bg-accent" />
              </View>
              <Text role="header" class="text-title font-semibold text-foreground">Kuroko Studio</Text>
              <Text class="text-lead text-muted-foreground">{t("Write, stage and rehearse visual novels.")}</Text>
            </View>
            <If when={recents().length > 0}>
              <View class="flex-row gap-3">
                <Button size="lg" icon="folder" onPress={() => void open()}>{t("Open a folder")}</Button>
                <Button size="lg" variant="primary" icon="plus" onPress={() => making.set({ starter: false })}>{t("New game")}</Button>
              </View>
            </If>
          </View>
          <If
            when={recents().length > 0}
            else={
              <View class="@container">
                <View class="gap-4 @min-[760px]:flex-row">
                  <Way icon="scene" title={t("Start a story")} hint={t("One empty scene, ready to be written. Cast, pictures and sound come as you need them.")}>
                    <Button variant="primary" onPress={() => making.set({ starter: false })}>{t("New game")}</Button>
                  </Way>
                  <Way icon="play" title={t("See how one is made")} hint={t("A short, finished story with choices and two endings. Play it, take it apart, change it.")}>
                    <Button onPress={() => making.set({ starter: true })}>{t("Get the example")}</Button>
                  </Way>
                  <Way icon="folder" title={t("Go on with a game")} hint={t("Open its folder, the one with kuroko.json in it, or drop it on this window.")}>
                    <Button onPress={() => void open()}>{t("Open a folder")}</Button>
                  </Way>
                </View>
              </View>
            }
          >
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
        </View>
      </Scroll>
      <NewGame asked={making()} near={parentOfLatest()} onClose={() => making.set(null)} onCreate={props.onCreate} />
    </FileDrop>
  );
}

/** One of the ways to a first game. */
function Way(props: { icon: IconName; title: string; hint: string; children: JSX.Element }): JSX.Element {
  return (
    <View class="flex-1 items-start gap-5 rounded-(--radius-popup) border border-border bg-card p-5">
      <Icon name={props.icon} size="lg" class="tint-accent" />
      <View class="flex-1 gap-1.5">
        <Text role="header" class="text-lead font-semibold text-foreground">{props.title}</Text>
        <Text class="text-body text-pretty text-muted-foreground">{props.hint}</Text>
      </View>
      {props.children}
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
