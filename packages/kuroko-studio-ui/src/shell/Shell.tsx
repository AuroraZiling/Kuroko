import { cleanup, computed, effect, keymap, type JSX, signal, Text, untracked, View } from "nsh";
import { ResizablePanel, TitleBar } from "nsh/base";
import { currentWindow, revealPath } from "nsh/desktop";
import { follow, loadFonts, PlayerView } from "kuroko-player-ui";

import { Agents } from "../agents";
import { sourceOf } from "../library/items";
import { Held } from "../library/Lift";
import { Timeline } from "../motion/Timeline";
import { writeBelow } from "../script/passage";
import { remember, settings } from "../settings";
import type { Caret, Studio, View as StudioView } from "../studio";
import { type Commands, complain, Icon, IconButton, Menu, RING, Tabs, type TabItem } from "../ui";
import { Board } from "../board/Board";
import { Play } from "../stage/play";
import { Playtest } from "../stage/playtest";
import { Rehearsal } from "../stage/rehearsal";
import { wear } from "../theme";
import { t, told, w } from "../words";
import { Checks } from "./Checks";
import { openChecks, toggleChecks } from "./drawer";
import { Conflicts } from "./Conflicts";
import { Finder } from "./Finder";
import { toggleList } from "./lists";
import { Making } from "./Making";
import { Pane, Panes } from "./Panes";
import { PlayBar } from "./PlayBar";
import { PlayButton } from "./PlayButton";
import { PlayValues } from "./PlayValues";
import { Rail, SECTIONS } from "./Rail";
import { Share } from "./Share";
import { tongues } from "./tongues";
import { Kept, Write } from "./Write";

const VIEWS: readonly TabItem<StudioView>[] = [
  { value: "write", label: w("Write") },
  { value: "map", label: w("Story map") },
];

/** Shorter than anybody notices, and longer than a key repeats. */
const REST_MS = 40;

export interface ShellProps {
  studio: Studio;
  onOpen: () => void;
  onLeave: () => void;
}

/** The window of an open game. */
export function Shell(props: ShellProps): JSX.Element {
  const { studio } = props;
  const finding = signal(false);
  // Left open the last time, it shows what there is in this game.
  if (untracked(settings).problems) openChecks(studio);
  const rehearsal = new Rehearsal(studio);
  const play = new Play(studio);
  const playtest = new Playtest(studio);
  const playing = () => play.player() !== null;
  void new Agents(studio, rehearsal, play, currentWindow()).attend();
  cleanup(() => {
    rehearsal.close();
    play.close();
    void playtest.stop();
  });
  // A running game has every change at once.
  follow(studio.revision, () => {
    play.update();
    playtest.update();
  });
  studio.onDisk = (files) => playtest.outdated(files);
  // Two of them at once are too many.
  rehearsal.hushed = () => playing() || playtest.state() !== "off" || studio.listener.heard() !== null;
  const { hand } = studio;
  hand.scenery = () => rehearsal.scene()?.backdrop ?? null;
  hand.put = (item) => {
    if (!rehearsal.take(item)) writeBelow(studio, sourceOf(studio, item));
  };
  effect(() => {
    if (hand.holding()) cleanup(keymap.bind({ escape: () => hand.forget() }, { scope: "window" }));
  });
  const startAt = (from: Caret | null) => {
    studio.listener.stop();
    void playtest.stop();
    void play.start(from);
  };
  const start = (here = false) => startAt(here ? studio.caret() : null);
  follow(playtest.state, (state) => state === "running" && play.stop());
  // The rehearsal shows the beat at the caret, once the caret rests for a moment.
  let rest: number | undefined;
  effect(() => {
    studio.caret();
    studio.revision();
    clearTimeout(rest);
    rest = setTimeout(() => rehearsal.attend(), REST_MS);
  });
  const look = computed(() => JSON.stringify([studio.snapshot().look, playing()]));
  follow(look, () => wear(studio.snapshot().look, playing()));
  // The game's fonts are read as they come. What is drawn with them follows by itself, but for the theme.
  const fonts = computed(() => studio.snapshot().assets.filter(({ kind }) => kind === "font").map(({ file }) => file).join("\n"));
  effect(() => {
    const files = fonts().split("\n").filter(Boolean);
    if (files.length === 0) return;
    void loadFonts(files, (file) => studio.project.registerFont(file)).then(() => wear(studio.snapshot().look, playing()));
  });
  const toggleStage = () => studio.view() === "write" && remember({ stage: !settings().stage });
  studio.shortcuts = {
    "mod+s": () => void studio.save(),
    "mod+k": () => finding.set(true),
    ...Object.fromEntries(SECTIONS.map(({ section }, index) => [`mod+${index + 1}`, () => studio.open(section)])),
    "mod+8": () => studio.view.set("map"),
    "mod+b": () => toggleList(studio),
    "mod+shift+b": toggleStage,
    "mod+shift+m": () => toggleChecks(studio),
    f5: () => start(),
    "shift+f5": () => start(true),
  };
  // A game that is played has keys of its own, F5 among them.
  effect(() => {
    const keys = playing() ? { "shift+f5": () => play.stop() } : studio.shortcuts;
    cleanup(keymap.bind(keys, { scope: "window" }));
  });
  // A field takes back what was typed in it; from anywhere else it is the script that is meant.
  effect(() => {
    if (playing()) return;
    const redo = () => studio.retrace(true);
    cleanup(
      keymap.bind({ "mod+z": () => studio.retrace(false), "mod+shift+z": redo, "mod+y": redo }, { scope: "window", when: "notEditing" }),
    );
  });
  const game = (): Commands => [
    { label: t("Save everything"), icon: "save", keys: "mod+s", run: () => studio.save() },
    {
      label: t("Show in the file manager"),
      icon: "folder",
      run: () => void revealPath(studio.snapshot().folder).catch((error: unknown) => complain(t("The folder was not shown"), error)),
    },
    null,
    ...(["system", "light", "dark"] as const).map((scheme) => ({
      label: { system: t("Look as the system does"), light: t("Light"), dark: t("Dark") }[scheme],
      checked: settings().scheme === scheme,
      run: () => remember({ scheme }),
    })),
    null,
    { label: t("Studio's language"), icon: "languages", commands: tongues() },
    null,
    { label: t("Open another game…"), icon: "folder", run: props.onOpen },
    { label: t("Close the game"), icon: "close", run: props.onLeave },
  ];
  /** A movement is open below the stage, which shows it. */
  const moving = () => studio.motion.opened() !== null && studio.view() === "write";
  const unsaved = () => studio.snapshot().unsaved.length;
  return (
    <>
      <View class={playing() ? "hidden" : "flex-1 bg-background"}>
        <TitleBar class="h-12 flex-row items-center gap-3 bg-background">
          <View class="flex-1 flex-row items-center gap-2 pl-2">
            <Menu
              commands={game()}
              trigger={
                <View class={`h-9 max-w-80 shrink flex-row items-center gap-1.5 rounded-(--radius-control) px-3 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}>
                  <Text class="truncate shrink text-body font-semibold text-foreground">{studio.snapshot().manifest.title}</Text>
                  <Icon name="chevronDown" size="sm" class="tint-faint" />
                </View>
              }
            />
            <If when={unsaved() > 0} else={<Text class="text-note text-faint">{t("Saved")}</Text>}>
              <View accessibilityLabel={t("unsaved changes")} class="flex-row items-center gap-1.5">
                <View class="size-2 rounded-full bg-accent" />
                <Text class="text-note text-muted-foreground">{t("Not saved yet")}</Text>
              </View>
            </If>
          </View>
          <Tabs label={t("View")} items={told(VIEWS)} value={studio.view()} onChange={studio.view.set} />
          <View class="flex-1 flex-row items-center justify-end gap-2 pr-3">
            <IconButton
              icon="panelRight"
              label={settings().stage ? t("Hide the stage") : t("Show the stage")}
              keys="mod+shift+b"
              disabled={studio.view() !== "write"}
              onPress={toggleStage}
            />
            <IconButton icon="search" label={t("Find anything")} keys="mod+k" onPress={() => finding.set(true)} />
            <Share studio={studio} />
            <PlayButton playtest={playtest} onPlay={start} />
          </View>
        </TitleBar>
        <View class="flex-1 flex-row">
          <Rail studio={studio} />
          <View class="flex-1 overflow-hidden rounded-tl-(--radius-popup) border-t border-l border-border bg-panel">
            <Conflicts studio={studio} />
            <Panes axis="vertical" label={t("Resize the problems")}>
              <ResizablePanel minSize={320}>
                <Kept shown={studio.view() === "write"}>{() => <Write studio={studio} rehearsal={rehearsal} playtest={playtest} />}</Kept>
                <Kept shown={studio.view() === "map"}>{() => <Board studio={studio} onPlay={startAt} />}</Kept>
              </ResizablePanel>
              <Pane name="motion" fixed visible={moving()}>
                <If when={moving()}>
                  <Timeline studio={studio} />
                </If>
              </Pane>
              <Pane name="problems" fixed visible={settings().problems && !moving()}>
                <Checks studio={studio} />
              </Pane>
            </Panes>
          </View>
        </View>
        <Finder studio={studio} open={finding()} onClose={() => finding.set(false)} />
        <Making studio={studio} />
        <If when={studio.hand.holding()}>
          {/* Nothing under the pointer is to be pressed meanwhile, and nothing looks as if it was. */}
          <View class="absolute inset-0 cursor-grabbing" />
        </If>
        <Held studio={studio} />
      </View>
      <If when={play.player()}>
        {(player) => {
          const bar = () => (
            <PlayBar title={studio.snapshot().manifest.title} onStop={() => play.stop()}>
              <PlayValues studio={studio} play={play} />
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
