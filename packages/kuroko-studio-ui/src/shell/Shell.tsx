import { cleanup, computed, effect, keymap, type JSX, signal, Text, View } from "nsh";
import { Button as Base, TitleBar } from "nsh/base";
import { currentWindow, revealPath } from "nsh/desktop";
import { follow } from "kuroko-player-ui";

import { Agents } from "../agents";
import { remember, settings } from "../settings";
import type { Studio, WorkspaceName } from "../studio";
import { type Commands, complain, Icon, Menu, RING, Tabs, type TabItem } from "../ui";
import { Board } from "../board/Board";
import { Look } from "../look/Look";
import { Script } from "../script/Script";
import { Playtest } from "../stage/playtest";
import { Rehearsal } from "../stage/rehearsal";
import { wear } from "../theme";
import { World } from "../world/World";
import { Conflicts } from "./Conflicts";
import { Finder } from "./Finder";
import { PlayButton } from "./PlayButton";

const WORKSPACES: readonly TabItem<WorkspaceName>[] = [
  { value: "world", label: "Bible and cast", icon: "book" },
  { value: "board", label: "Storyboard", icon: "board" },
  { value: "script", label: "Stage and script", icon: "speech" },
  { value: "look", label: "Theme and export", icon: "palette" },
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
  const rehearsal = new Rehearsal(studio);
  const playtest = new Playtest(studio);
  void new Agents(studio, rehearsal, currentWindow()).attend();
  cleanup(() => {
    rehearsal.close();
    void playtest.stop();
  });
  // A running game has every change at once.
  follow(studio.revision, () => playtest.update());
  studio.onDisk = (files) => playtest.outdated(files);
  // Two of them at once are too many.
  rehearsal.hushed = () => playtest.state() !== "off";
  // The rehearsal shows the beat at the caret, once the caret rests for a moment.
  let rest: number | undefined;
  effect(() => {
    studio.caret();
    studio.revision();
    clearTimeout(rest);
    rest = setTimeout(() => rehearsal.attend(), REST_MS);
  });
  const look = computed(() => JSON.stringify(studio.snapshot().look));
  follow(look, () => wear(studio.snapshot().look));
  studio.shortcuts = {
    "mod+s": () => void studio.save(),
    "mod+k": () => finding.set(true),
    "mod+1": () => studio.workspace.set("world"),
    "mod+2": () => studio.workspace.set("board"),
    "mod+3": () => studio.workspace.set("script"),
    "mod+4": () => studio.workspace.set("look"),
    f5: () => void playtest.start(),
    "shift+f5": () => void playtest.start(true),
  };
  keymap.bind(studio.shortcuts, { scope: "window" });
  const game = (): Commands => [
    { label: "Save everything", icon: "save", keys: "mod+s", run: () => studio.save() },
    {
      label: "Show in the file manager",
      icon: "folder",
      run: () => void revealPath(studio.snapshot().folder).catch((error: unknown) => complain("The folder was not shown", error)),
    },
    null,
    ...(["system", "light", "dark"] as const).map((scheme) => ({
      label: { system: "Look as the system does", light: "Light", dark: "Dark" }[scheme],
      checked: settings().scheme === scheme,
      run: () => remember({ scheme }),
    })),
    null,
    { label: "Open another game…", icon: "folder", run: props.onOpen },
    { label: "Close the game", icon: "close", run: props.onLeave },
  ];
  const unsaved = () => studio.snapshot().unsaved.length;
  return (
    <View class="flex-1 bg-background">
      <TitleBar class="h-10 flex-row items-center gap-3 border-b border-border bg-background">
        <View class="flex-1 flex-row items-center pl-2">
          <Menu
            commands={game()}
            trigger={
              <View class={`h-8 max-w-72 flex-row items-center gap-2 rounded-(--radius-control) px-2.5 hover:bg-hover active:bg-press ${RING}`}>
                <Text class="truncate text-sm font-semibold text-foreground">{studio.snapshot().manifest.title}</Text>
                <If when={unsaved() > 0}>
                  <View accessibilityLabel="unsaved changes" class="size-1.5 rounded-full bg-accent" />
                </If>
                <Icon name="chevronDown" size="sm" class="tint-faint" />
              </View>
            }
          />
        </View>
        <Tabs label="Workspace" items={WORKSPACES} value={studio.workspace()} onChange={studio.workspace.set} />
        <View class="flex-1 flex-row items-center justify-end gap-2 pr-2">
          <Base
            accessibilityLabel="Find anything"
            onPress={() => finding.set(true)}
            class={`h-7 w-44 flex-row items-center gap-2 rounded-(--radius-control) border border-input bg-field px-2 transition-colors duration-120 hover:bg-muted ${RING}`}
          >
            <Icon name="search" size="sm" class="tint-faint" />
            <Text class="flex-1 text-xs text-faint">Find</Text>
            <Text class="text-xs text-faint">{keymap.label("mod+k")}</Text>
          </Base>
          <PlayButton playtest={playtest} />
        </View>
      </TitleBar>
      <Conflicts studio={studio} />
      <View class="flex-1">
        <Workspace studio={studio} name="world">{() => <World studio={studio} />}</Workspace>
        <Workspace studio={studio} name="board">{() => <Board studio={studio} />}</Workspace>
        <Workspace studio={studio} name="script">{() => <Script studio={studio} rehearsal={rehearsal} />}</Workspace>
        <Workspace studio={studio} name="look">{() => <Look studio={studio} rehearsal={rehearsal} />}</Workspace>
      </View>
      <Finder studio={studio} open={finding()} onClose={() => finding.set(false)} />
    </View>
  );
}

/** Keeps every workspace that was looked at as it was left. */
function Workspace(props: { studio: Studio; name: WorkspaceName; children: () => JSX.Element }): JSX.Element {
  const seen = signal(false);
  const shown = () => props.studio.workspace() === props.name;
  return (
    <If when={shown() || seen()}>
      {() => {
        queueMicrotask(() => seen.set(true));
        return <View class={shown() ? "flex-1" : "hidden"}>{props.children()}</View>;
      }}
    </If>
  );
}
