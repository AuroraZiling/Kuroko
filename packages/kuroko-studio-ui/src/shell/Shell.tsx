import { cleanup, computed, effect, keymap, type JSX, signal, Text, View, windowSize } from "nsh";
import { ResizablePanel, TitleBar } from "nsh/base";
import { currentWindow, revealPath } from "nsh/desktop";
import { follow, loadFonts, PlayerView } from "kuroko-player-ui";

import { Agents } from "../agents";
import { drawerOpen, toggleDrawer, toggleFocus, toggleStage } from "../arrangement";
import { sourceOf, spaced } from "../library/items";
import { Held } from "../library/Lift";
import { reviewed } from "../languages/tongues";
import { Timeline } from "../motion/Timeline";
import { writeBelow } from "../script/passage";
import { remember, settings } from "../settings";
import type { Caret, Studio, View as StudioView } from "../studio";
import { type Commands, complain, Icon, IconButton, keepTyped, Menu, RING, Tabs, type TabItem, type TabsRef } from "../ui";
import { Board } from "../board/Board";
import { Play } from "../stage/play";
import { Playtest } from "../stage/playtest";
import { Rehearsal } from "../stage/rehearsal";
import { wear } from "../theme";
import { t, told, w } from "../words";
import { Checks } from "./Checks";
import { Arrivals } from "../library/Arrivals";
import { Changing } from "../library/Changing";
import { Viewing } from "../library/Viewer";
import { Compare } from "./Compare";
import { Asked, Conflicts } from "./Conflicts";
import { toggleChecks } from "./diagnosis";
import { Finder } from "./Finder";
import { Kept } from "./Kept";
import { Making } from "./Making";
import { Pane, Panes, squeezed } from "./Panes";
import { PlayBar } from "./PlayBar";
import { PlayButton } from "./PlayButton";
import { PlayValues } from "./PlayValues";
import { Recovered } from "./Recovered";
import { Share } from "./Share";
import { StatusBar } from "./StatusBar";
import { tongues } from "./tongues";
import { Workbench } from "./Workbench";

/** The one way around Studio. Everything else is a part of one of these. */
const VIEWS: readonly TabItem<StudioView>[] = [
  { value: "write", label: w("Write") },
  { value: "map", label: w("Story Map") },
  { value: "bible", label: w("Bible") },
  { value: "look", label: w("Look") },
];

/** The bar at the top and the one at the foot. */
const BARS = 48 + 27;
/** What the workspace needs above what opens below it. */
const WORK_MIN = 320;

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
  rehearsal.hushed = () => playing() || playtest.state() !== "off" || (studio.listener.heard() !== null && !studio.listener.mixed()) || studio.viewer.item()?.kind === "video";
  const { hand } = studio;
  hand.scenery = () => rehearsal.scene()?.backdrop ?? null;
  hand.aim = (item) => rehearsal.aim(item);
  hand.put = (item) => {
    if (!rehearsal.take(item)) writeBelow(studio, sourceOf(studio, item));
    studio.library.used(item);
    // Out of the Bible, to where it can be seen.
    studio.toScript();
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
  /** Where the caret is, as the writer calls it. */
  const here = () => {
    const beat = rehearsal.beat();
    const scene = beat && studio.snapshot().scenes.find(({ id }) => id === beat.scene);
    if (!beat || !scene) return null;
    const part = scene.labels.find(({ id }) => id === beat.label)?.title ?? spaced(beat.label);
    return [scene.title, part, t("Beat %{number}", { number: beat.number })].join(" · ");
  };
  follow(playtest.state, (state) => state === "running" && play.stop());
  // The rehearsal shows the beat at the caret, once the caret rests for a moment.
  let rest: number | undefined;
  effect(() => {
    studio.caret();
    studio.scene();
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
  const writing = () => studio.view() === "write";
  const { full } = rehearsal;
  // The stage fills the screen, and not only the window.
  const window = currentWindow();
  follow(full, (on) => {
    window.setMode(on ? "fullScreen" : "normal");
    // What had the keyboard is under the rest again, or gone.
    if (!on && !rehearsal.handed()) requestAnimationFrame(arrive);
  });
  effect(() => {
    if (full()) cleanup(keymap.bind({ escape: () => full.set(false) }, { scope: "window" }));
  });
  // It fills the screen only while it is what the writer looks at: whoever goes somewhere else sees that. What was done
  // there last is written by then.
  follow(studio.view, () => {
    studio.settle();
    full.set(false);
  });
  follow(() => studio.staged(), (on) => void (on || full.set(false)));
  follow(studio.checking, (on) => void (on && full.set(false)));
  follow(studio.visit, (visit) => void (visit?.focus && full.set(false)));
  /** How much room what stands at the end of the title bar takes. */
  const tools = signal(0);
  let workspaces: TabsRef | undefined;
  /** Gives the keyboard to where the writer is now: the script at its caret, else the name of the workspace. */
  const arrive = () => {
    if (writing() && studio.caret() !== null) studio.toCaret();
    else workspaces?.focus();
  };
  const turnTo = (view: StudioView) => {
    studio.turnTo(view);
    arrive();
  };
  studio.arrived = arrive;
  // Where the writer is, for the next time they open the game.
  follow(
    () => studio.here(),
    () => studio.memory.touch(),
  );
  const save = () => {
    // Also what is still being typed.
    keepTyped();
    // Whoever saves everything is told again of what cannot be saved.
    if (!studio.save()) studio.comparing.recall();
  };
  studio.shortcuts = {
    "mod+s": save,
    "mod+k": () => finding.set(true),
    ...Object.fromEntries(VIEWS.map(({ value }, index) => [`mod+${index + 1}`, () => turnTo(value)])),
    "mod+b": () => writing() && !full() && toggleDrawer(studio),
    // Where nothing stands beside a stage there is none to hide, and none to come back to hidden.
    "mod+shift+b": () => (writing() || reviewed(studio) !== null) && toggleStage(studio),
    "mod+shift+f": () => writing() && !full() && toggleFocus(studio),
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
    { label: t("Save everything"), icon: "save", keys: "mod+s", run: save },
    {
      label: t("Show in the file manager"),
      icon: "folder",
      run: () => void revealPath(studio.snapshot().folder).catch((error: unknown) => complain(t("The folder was not shown"), error)),
    },
    { label: t("Kept versions…"), icon: "clock", run: () => studio.comparing.listing.set(true) },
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
  const moving = () => studio.motion.opened() !== null && writing();
  // Whoever asks for the problems sees them. The movement is under them as it was left.
  const timing = () => moving() && !studio.checking() && !full();
  const checking = () => studio.checking() && !full();
  const below = computed(() => squeezed([timing() ? "motion" : "problems"], windowSize().height - BARS - WORK_MIN));
  return (
    <>
      <View class={playing() ? "hidden" : "flex-1 bg-background"}>
        <TitleBar class={full() ? "hidden" : "h-12 flex-row items-center gap-3 bg-background"}>
          <View class="flex-1 flex-row items-center pl-2">
            <Menu
              commands={game()}
              trigger={
                <View class={`h-9 max-w-80 shrink flex-row items-center gap-1.5 rounded-(--radius-control) px-3 transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}>
                  <Text class="truncate shrink text-body font-semibold text-foreground">{studio.snapshot().manifest.title}</Text>
                  <Icon name="chevronDown" size="sm" class="tint-faint" />
                </View>
              }
            />
          </View>
          <Tabs
            ref={(tabs) => {
              workspaces = tabs;
            }}
            look="line"
            label={t("Workspace")}
            items={told(VIEWS)}
            value={studio.view()}
            onChange={(view) => studio.turnTo(view)}
          />
          {/* The workspaces stand in the middle until there is no room for that: these give none of theirs. */}
          <View class="flex-1 flex-row justify-end pr-3" style={{ minWidth: tools() }}>
            <View class="shrink-0 flex-row items-center gap-2" onLayout={({ bounds }) => tools.set(Math.ceil(bounds.size.width) + 12)}>
              <If when={writing()}>
                <IconButton
                  icon="panelLeft"
                  label={drawerOpen(studio) ? t("Hide the drawer") : t("Show the drawer")}
                  keys="mod+b"
                  onPress={() => toggleDrawer(studio)}
                />
              </If>
              <IconButton icon="search" label={t("Find anything")} keys="mod+k" onPress={() => finding.set(true)} />
              <Share studio={studio} />
              <PlayButton playtest={playtest} onPlay={start} here={here} />
            </View>
          </View>
        </TitleBar>
        <View class={`flex-1 bg-panel ${full() ? "" : "border-t border-border"}`}>
          <Conflicts studio={studio} />
          <Panes axis="vertical" label={t("Resize the problems")}>
            <ResizablePanel minSize={WORK_MIN}>
              <Kept shown={studio.view() !== "map"}>{() => <Workbench studio={studio} rehearsal={rehearsal} playtest={playtest} />}</Kept>
              <Kept shown={studio.view() === "map"}>{() => <Board studio={studio} onPlay={startAt} />}</Kept>
            </ResizablePanel>
            <Pane name="motion" fixed most={below().motion} visible={timing()}>
              <If when={moving()}>
                <Timeline studio={studio} />
              </If>
            </Pane>
            <Pane name="problems" fixed most={below().problems} visible={checking()}>
              <Checks studio={studio} />
            </Pane>
          </Panes>
        </View>
        <View class={full() ? "hidden" : ""}>
          <StatusBar studio={studio} rehearsal={rehearsal} playtest={playtest} onSave={save} />
        </View>
        <Finder studio={studio} open={finding()} onClose={() => finding.set(false)} />
        <Making studio={studio} />
        <Asked studio={studio} />
        <Recovered studio={studio} />
        <Compare studio={studio} />
        <Arrivals studio={studio} />
        <Changing studio={studio} />
        <Viewing studio={studio} rehearsal={rehearsal} />
        <If when={studio.hand.holding()}>
          {/* Nothing under the pointer is to be pressed meanwhile, and nothing looks as if it was. */}
          <View class="absolute inset-0 cursor-grabbing" />
        </If>
        <Held studio={studio} />
      </View>
      <If when={play.player()}>
        {(player) => {
          const bar = () => (
            <PlayBar
              title={studio.snapshot().manifest.title}
              about={t("Instant Play: stand-ins for the screens of your own code")}
              onStop={() => play.stop()}
            >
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
