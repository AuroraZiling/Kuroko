// What can be done in the window of a game. The buttons and menus at its edges, the keys and the finder all have it from
// here: a command has one name, does one thing, and is there for all of them or for none.

import { platform } from "nsh";
import { revealPath } from "nsh/desktop";

import { arrange, type Arrangement, arrangement, drawerOpen, stageOpen, toggleDrawer, toggleFocus, toggleStage } from "../arrangement";
import { reviewed } from "../languages/tongues";
import { inserts } from "../script/insert";
import { pasteAsDialogue } from "../script/pasting";
import { variableOptions } from "../script/variables";
import { remember, settings } from "../settings";
import type { Playtest } from "../stage/playtest";
import type { Rehearsal } from "../stage/rehearsal";
import type { LookPart, Section, Studio, View } from "../studio";
import { type Command, type Commands, complain, type IconName } from "../ui";
import { pair } from "../wording";
import { t, w } from "../words";
import { toggleChecks } from "./diagnosis";
import type { Finding } from "./finding";
import { tongues } from "./tongues";

/** Back to where the writer was, and on again. On a Mac the arrows with Option go through words. */
export const [BACK, FORTH] = platform.os === "macos" ? (["mod+[", "mod+]"] as const) : (["alt+left", "alt+right"] as const);

/** The workspaces, by name. */
export const VIEWS: readonly { value: View; label: string; icon: IconName }[] = [
  { value: "write", label: w("Write"), icon: "speech" },
  { value: "map", label: w("Story Map"), icon: "branch" },
  { value: "bible", label: w("Bible"), icon: "book" },
  { value: "look", label: w("Look"), icon: "palette" },
];

const SECTIONS: readonly { value: Section; label: string; icon: IconName }[] = [
  { value: "cast", label: w("Cast"), icon: "person" },
  { value: "notes", label: w("Notes"), icon: "book" },
  { value: "pictures", label: w("Pictures"), icon: "image" },
  { value: "sound", label: w("Sound"), icon: "sound" },
  { value: "variables", label: w("Variables"), icon: "variable" },
  { value: "languages", label: w("Languages"), icon: "languages" },
];

const LOOKS: readonly { value: LookPart; label: string }[] = [
  { value: "theme", label: w("Theme") },
  { value: "title", label: w("Title screen") },
  { value: "screens", label: w("Arrangement") },
  { value: "screen", label: w("HUD") },
  { value: "again", label: w("Reading again") },
];

const WAYS: readonly { value: Arrangement; label: string; about: string; keys?: string }[] = [
  { value: "writing", label: w("Writing"), about: w("The page has the most room") },
  { value: "rehearsal", label: w("Rehearsal"), about: w("The stage has the most room") },
  { value: "focus", label: w("Focus"), about: w("Only the page, until you want the rest back"), keys: "mod+shift+f" },
];

/** What the window lends to its commands. */
export interface Window {
  studio: Studio;
  rehearsal: Rehearsal;
  playtest: Playtest;
  finding: Finding;
  /** Saves everything, also what is still being typed. */
  save: () => void;
  /** Opens a workspace and gives it the keyboard. */
  turnTo: (view: View) => void;
  /** Opens the way to the players. */
  share: () => void;
  /** Plays the game in this window; with `here`, from the line at the caret. */
  play: (here?: boolean) => void;
  /** What the line at the caret is called. */
  here: () => string | null;
  /** Opens another game. */
  open: () => void;
  leave: () => void;
}

/** The ways to play the game. */
export function playing({ playtest, play, here }: Pick<Window, "playtest" | "play" | "here">): Commands {
  const running = playtest.state() === "running";
  const busy = !running && playtest.state() !== "off";
  const there = here() ?? undefined;
  return [
    { caption: t("Instant Play"), about: t("Here in Studio, right away. Screens of your own code are replaced by stand-ins") },
    { label: t("From the title"), says: t("Instant Play, from the title"), icon: "play", keys: "f5", run: () => play() },
    { label: t("From this line"), says: t("Instant Play, from this line"), about: there, icon: "next", keys: "shift+f5", run: () => play(true) },
    null,
    { caption: t("In a window of its own"), about: t("The game as players get it, with the screens of your own code. Takes longer to open") },
    { label: t("From the title"), says: t("In a window of its own, from the title"), icon: "screen", disabled: busy, run: () => void playtest.start() },
    { label: t("From this line"), says: t("In a window of its own, from this line"), about: there, icon: "next", disabled: busy, run: () => void playtest.start(true) },
    { label: t("Close the game's window"), icon: "stop", disabled: !running, run: () => void playtest.stop() },
  ];
}

/** How the window is shared between the page and what is beside it. */
export const arranging = (studio: Studio): Command[] =>
  WAYS.map(({ value, label, about, keys }) => ({
    label: t(label),
    about: t(about),
    icon: "columns",
    keys,
    checked: arrangement(studio) === value,
    // The page alone is a way to be in for a while: its keys lead there and back.
    run: () => (value === "focus" && arrangement(studio) === "focus" ? toggleFocus(studio) : arrange(studio, value)),
  }));

/** What is done with the game as a whole, under its title. */
export const about = ({ studio, save, open, leave }: Pick<Window, "studio" | "save" | "open" | "leave">): Commands => [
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
    says: { system: t("Studio looks as the system does"), light: t("Studio is light"), dark: t("Studio is dark") }[scheme],
    checked: settings().scheme === scheme,
    run: () => remember({ scheme }),
  })),
  null,
  { label: t("Studio's language"), icon: "languages", commands: tongues() },
  null,
  { label: t("Open another game…"), icon: "folder", run: open },
  { label: t("Close the game"), icon: "close", run: leave },
];

/** What goes into the script most, below the line at the caret or into its words. */
const puttingIn = (studio: Studio): Commands => [
  { label: t("Paste as dialogue…"), icon: "speech", keys: "mod+shift+v", run: () => void pasteAsDialogue(studio) },
  ...inserts(studio)
    .filter(({ id }) => ["choice", "label", "if"].includes(id))
    .map(({ title, hint, icon, make }) => ({ label: t("Add: %{what}", { what: title }), about: hint, icon, run: () => studio.put(make()) })),
  {
    label: t("Say the value of a variable"),
    icon: "variable",
    disabled: variableOptions(studio.snapshot()).length === 0,
    commands: variableOptions(studio.snapshot()).map(({ value }) => ({ label: value, icon: "variable", run: () => studio.type(`{{${value}}}`) })),
  },
];

/** Commands that belong together. */
export interface Family {
  name: string;
  /** What they are done to, where that is not the whole game. */
  about?: string;
  commands: Commands;
  /** Their keys are only theirs where the keyboard is, and not the window's. */
  local?: boolean;
}

/** Everything that can be done now. What cannot be done where the writer is, is there all the same, and says so. */
export function families(window: Window): Family[] {
  const { studio, rehearsal, finding, turnTo, share, here } = window;
  const writing = studio.view() === "write";
  const full = rehearsal.full();
  const beside = writing || reviewed(studio) !== null;
  return [
    { name: t("At this line"), about: here() ?? undefined, commands: writing ? studio.commandsHere() : [], local: true },
    { name: t("Put in at this line"), commands: writing && studio.scene() !== null ? puttingIn(studio) : [] },
    {
      name: t("Go to"),
      commands: [
        ...VIEWS.map(({ value, label, icon }, index) => ({ label: t(label), icon, keys: `mod+${index + 1}`, checked: studio.view() === value, run: () => turnTo(value) })),
        ...SECTIONS.map(({ value, label, icon }) => ({ label: pair(t("Bible"), t(label)), icon, run: () => studio.open(value) })),
        ...LOOKS.map(({ value, label }) => ({ label: pair(t("Look"), t(label)), icon: "palette" as const, run: () => studio.openLook(value) })),
        { label: t("Back to where you were"), icon: "chevronLeft", keys: BACK, disabled: !studio.canTurn(false), run: () => studio.turnBack(false) },
        { label: t("Forward again"), icon: "chevronRight", keys: FORTH, disabled: !studio.canTurn(true), run: () => studio.turnBack(true) },
        { label: t("What is wrong with the game"), icon: "warning", keys: "mod+shift+m", checked: studio.checking(), run: () => toggleChecks(studio) },
      ],
    },
    {
      name: t("Find"),
      commands: [
        { label: t("Find anything"), icon: "search", keys: "mod+k", run: () => finding.start() },
        { label: t("The next of what was found"), icon: "down", keys: "f4", disabled: !finding.canStep(1), run: () => finding.step(1) },
        { label: t("The one before of what was found"), icon: "up", keys: "shift+f4", disabled: !finding.canStep(-1), run: () => finding.step(-1) },
        { label: t("All commands"), icon: "more", keys: "mod+shift+p", run: () => finding.start(">") },
        { label: t("Keyboard shortcuts"), icon: "info", keys: "f1", run: () => finding.start("?") },
      ],
    },
    { name: t("Play||the game"), commands: playing(window) },
    {
      name: t("Make something new"),
      commands: [
        { label: t("New scene"), icon: "scene", run: () => studio.making.set("scene") },
        { label: t("New character"), icon: "person", run: () => studio.making.set("character") },
        { label: t("New page"), icon: "book", run: () => studio.making.set("page") },
        { label: t("New glossary entry"), icon: "book", run: () => studio.making.set("entry") },
        { label: t("New movement"), icon: "move", run: () => studio.making.set("movement") },
      ],
    },
    {
      name: t("The window"),
      commands: [
        { label: drawerOpen(studio) ? t("Hide the drawer") : t("Show the drawer"), icon: "panelLeft", keys: "mod+b", disabled: !writing || full, run: () => toggleDrawer(studio) },
        { label: stageOpen(studio) ? t("Hide the stage") : t("Show the stage"), icon: "panelRight", keys: "mod+shift+b", disabled: !beside, run: () => toggleStage(studio) },
        // By itself such a name has to say what is arranged; in the menu the button does.
        ...arranging(studio).map((command) => ({ ...command, says: t("Arrange the window: %{way}", { way: command.label }), disabled: !writing || full })),
      ],
    },
    { name: t("The game"), commands: [{ label: t("Export the game"), icon: "export", run: share }, ...about(window)] },
  ];
}

/** A command as it is found: by itself, with a name that says it all. */
export interface Found {
  /** The same one has the same id for as long as Studio speaks one language. */
  id: string;
  family: Family;
  name: string;
  command: Command;
}

/** Every one of them, also those in menus of their own. */
export function commandsOf(window: Window): Found[] {
  const flat = (family: Family, commands: Commands, within = ""): Found[] =>
    commands.flatMap((command) => {
      if (command === null || "caption" in command) return [];
      const own = command.says ?? command.label;
      const name = within === "" ? own : pair(within, own);
      return command.commands === undefined ? [{ id: `${family.name}/${name}`, family, name, command }] : flat(family, command.commands, own);
    });
  return families(window).flatMap((family) => flat(family, family.commands));
}

/** Does a command, unless it cannot be done by now. */
export function carryOut(window: Window, id: string): boolean {
  const found = commandsOf(window).find((one) => one.id === id);
  if (found === undefined || found.command.disabled) return false;
  found.command.run?.();
  return true;
}

/** What the keys of the window do, whatever has the keyboard. */
export function shortcuts(window: Window): { [keystroke: string]: () => void } {
  const keyed = () => commandsOf(window).filter(({ family, command }) => !family.local && command.keys !== undefined);
  const press = (keys: string) => () => {
    const command = keyed().find((one) => one.command.keys === keys)?.command;
    if (command !== undefined && !command.disabled) command.run?.();
  };
  return Object.fromEntries(keyed().map(({ command }) => [command.keys!, press(command.keys!)]));
}

/** Keys that belong to a place, and to nothing that could be done from anywhere. */
export interface Hint {
  where: string;
  keys: string;
  does: string;
}

export const LOCAL_KEYS: readonly Hint[] = [
  { where: w("In the script"), keys: "tab", does: w("Who says the line: the next one") },
  { where: w("In the script"), keys: "shift+tab", does: w("Who says the line: the one before") },
  { where: w("In the script"), keys: "mod+enter", does: w("Change what the caret is on") },
  { where: w("In the script"), keys: "alt+enter", does: w("Preview a card, or listen to it") },
  { where: w("In the script"), keys: "mod+shift+i", does: w("Look up who speaks, or the word at the caret") },
  { where: w("In the script"), keys: "shift+enter", does: w("A new line below a card") },
  { where: w("In the script"), keys: "alt+up", does: w("Move the block up") },
  { where: w("In the script"), keys: "alt+down", does: w("Move the block down") },
  { where: w("In the script"), keys: "mod+b", does: w("Bold, while words are selected") },
  { where: w("In the script"), keys: "mod+i", does: w("Slanted, while words are selected") },
  { where: w("In the script"), keys: "mod+z", does: w("Take the last change back") },
  { where: w("In the script"), keys: "mod+shift+z", does: w("Do it again") },
  { where: w("In a list of files"), keys: "enter", does: w("Put it in at this line") },
  { where: w("In a list of files"), keys: "space", does: w("Preview it, or listen to it") },
  { where: w("In a list of files"), keys: "shift+f10", does: w("Everything that can be done with it") },
  { where: w("On the stage"), keys: "space", does: w("On to the next line") },
  { where: w("On the stage"), keys: "pageup", does: w("Back to the line before") },
  { where: w("On the story map"), keys: "enter", does: w("Open the part in the script") },
  { where: w("On the story map"), keys: "mod+f", does: w("Find a part") },
  { where: w("On the story map"), keys: "0", does: w("Show the whole story") },
  { where: w("On the story map"), keys: "c", does: w("Show where the caret is") },
  { where: w("In a translation"), keys: "mod+enter", does: w("Keep it and go on to the next") },
  { where: w("In a translation"), keys: "mod+shift+enter", does: w("Back to the one before") },
];
