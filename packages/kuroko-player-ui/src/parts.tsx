// The parts of the player that a game brings itself, from files in its `ui/`:
// what each of them gets, and the player's own in the place of one that fails.

import { ErrorBoundary, type JSX } from "nsh";
import { t } from "nsh/i18n";

import { type Player, type PageName, QUICK_SLOT } from "./player";
import type { Parts } from "./runtime/custom";
import type { Action, PartProps, Reach } from "./runtime/game-ui";
import { type Frame, useControl } from "./ui";

/** What a part or a screen of the game's own is reached and read aloud with. Its words are in the story's language. */
export function access(player: Player): { reach: Reach; say: (text: string) => void } {
  const language = () => player.game().language;
  return {
    reach(run, options = {}) {
      const { moved, press, ring } = useControl(run, { ...options, language, label: options.label ?? (() => ""), silent: true });
      const { ref, onFocusIn, onFocusOut } = moved;
      return { props: { ref, onFocusIn, onFocusOut }, press, marked: () => ring() !== "" };
    },
    say: (text) => player.voicing.tell([text], language()),
  };
}

/** What every part gets. `frame` is the one around it, read from `FrameContext` while it renders. */
export function partProps(player: Player, frame: () => Frame): PartProps {
  return {
    variables() {
      // Every beat may have changed them, and so may the profile that is taken up with the game.
      player.view();
      player.game();
      return player.variables();
    },
    language: () => player.game().language,
    ...access(player),
    room() {
      const { width, height, compact } = frame();
      return { width, height, compact };
    },
  };
}

export interface OwnPartProps {
  player: Player;
  part: keyof Parts;
  /** The player's own, for when the game's fails. */
  fallback: () => JSX.Element;
  children: JSX.Element;
}

/** Shows a part the game brings. A mistake in it must not end the game. */
export function OwnPart(props: OwnPartProps) {
  const failed = (error: unknown) => {
    // Not while the interface is being built: the notice is a part of it.
    queueMicrotask(() => props.player.partFailed(props.part, error));
    return props.fallback();
  };
  return <ErrorBoundary fallback={failed}>{props.children}</ErrorBoundary>;
}

// What the player can do, by the names the game's own parts know them by

const action = (player: Player, id: string, label: string, run: () => void, more: { on?: boolean; enabled?: boolean } = {}): Action => ({
  id,
  label,
  on: more.on ?? false,
  enabled: more.enabled ?? true,
  run() {
    player.sound("press");
    run();
  },
});

const open = (player: Player, page: PageName, label = t(`page.${page}`)) =>
  action(player, page, label, () => player.openPage(page), { on: player.page() === page });

/** What the title screen offers. */
export function titleActions(player: Player): Action[] {
  const newest = player.newestSave;
  const has = (page: PageName) => player.pages().includes(page);
  return [
    ...(newest === null ? [] : [action(player, "continue", t("title.continue"), () => void player.load(newest.slot))]),
    action(player, "start", t("title.start"), () => player.start()),
    open(player, "load"),
    open(player, "settings"),
    ...(has("gallery") ? [open(player, "gallery")] : []),
    ...(has("map") ? [open(player, "map")] : []),
    ...(player.controller() && player.quit !== null ? [action(player, "quit", t("title.quit"), player.quit)] : []),
  ];
}

export type QuickName =
  | "endReplay"
  | "save"
  | "load"
  | "quickSave"
  | "quickLoad"
  | "previousChoice"
  | "nextChoice"
  | "auto"
  | "skip"
  | "backlog"
  | "glossary"
  | "hide"
  | "settings";

/** What a reader wants without leaving the page. */
export function quickActions(player: Player): (Action & { id: QuickName })[] {
  const saves = () => [
    open(player, "save"),
    open(player, "load"),
    action(player, "quickSave", t("quick.save"), () => void player.save(QUICK_SLOT)),
    action(player, "quickLoad", t("quick.load"), () => player.askLoad(QUICK_SLOT), { enabled: player.saves().has(QUICK_SLOT) }),
  ];
  const list = [
    ...(player.replaying() ? [action(player, "endReplay", t("quick.endReplay"), () => player.endReplay())] : saves()),
    action(player, "previousChoice", t("quick.previousChoice"), () => void player.previousChoice()),
    action(player, "nextChoice", t("quick.nextChoice"), () => player.nextChoice(), { enabled: player.reading() }),
    action(player, "auto", t("quick.auto"), () => player.toggleAuto(), { on: player.auto() }),
    action(player, "skip", t("quick.skip"), () => player.toggleSkip(), { on: player.skipping() }),
    open(player, "backlog"),
    ...(player.game().glossary ? [action(player, "glossary", t("quick.glossary"), () => player.openGlossary())] : []),
    action(player, "hide", t("quick.hide"), () => player.toggleHidden()),
    open(player, "settings", t("quick.settings")),
  ];
  return list as (Action & { id: QuickName })[];
}

/** The pages of the menu, where it is open now. */
export function menuPages(player: Player): (Action & { id: PageName })[] {
  return player.pages().map((page) => open(player, page)) as (Action & { id: PageName })[];
}
