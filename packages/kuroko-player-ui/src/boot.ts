// Finding the game: next to the page on the web, next to the program (or in
// `KUROKO_GAME`) elsewhere.

import { platform, registerFont, setTheme } from "nsh";
import { Application } from "nsh/desktop";
import { KurokoSession } from "kuroko/runtime";

import { loadFonts } from "./fonts";
import { DEVICE_LANGUAGES, greet, speak } from "./language";
import { nativePads, webPads } from "./pad/source";
import { Player } from "./player";
import { nativeSpeech, webSpeech } from "./voicing/source";
import { studio } from "./remote";
import { nativeAddresses, webAddresses } from "./runtime/addresses";
import { collector, type CustomUi, type CustomUiApi, NO_CUSTOM_UI } from "./runtime/custom";
import type { Session } from "./runtime/protocol";
import { nativeSound, webSound } from "./runtime/sound";
import { gameTheme } from "./theme";

/** The folder of an exported game with its bundle, its assets and its compiled UI. */
const GAME = "game";

/** How long the first screen waits for the game's fonts. After that they come in when they are there. */
const FONTS_MS = 2500;

type Register = (api: CustomUiApi) => void;

/** Opens the game, its sound and its own UI. */
export async function openGame(): Promise<Player> {
  greet();
  const web = platform.os === "web";
  const session = web ? await fetchGame() : ((await KurokoSession.open()) as unknown as Session);
  const { url, file } = web ? webAddresses(session, GAME) : nativeAddresses(session);
  const custom = session.game.custom_ui ? await loadUi(web) : NO_CUSTOM_UI;
  const { fonts, theme } = session.game;
  const register = async (file: string) => (web ? (await registerFont(url(file))).family : session.registerFont(file));
  const read = loadFonts(fonts, register);
  await Promise.race([read, new Promise((resolve) => setTimeout(resolve, FONTS_MS))]);
  // Last: a compiled module brings the theme it was built with, and sets it.
  setTheme(gameTheme(theme));
  void read.then(() => setTheme(gameTheme(theme)));
  const remote = studio(session);
  const player = new Player({
    session,
    url,
    file,
    custom,
    sound: web ? webSound(session, url) : nativeSound(session),
    pads: web ? webPads() : nativePads(),
    // Phones have a screen reader of their own.
    speech: web ? webSpeech() : platform.desktop ? nativeSpeech() : undefined,
    quit: platform.desktop && !web ? () => Application.quit() : undefined,
    onBeat: remote.report,
    languages: DEVICE_LANGUAGES,
    onLanguage: speak,
  });
  await player.open();
  remote.follow(player);
  return player;
}

async function fetchGame(): Promise<Session> {
  const response = await fetch(`${GAME}/game.json`);
  if (!response.ok) throw new Error(`${GAME}/game.json: ${response.status} ${response.statusText}`);
  return new KurokoSession(await response.text()) as unknown as Session;
}

/** The game's own screens. Without them the story still plays, with storyboards in their place. */
async function loadUi(web: boolean): Promise<CustomUi> {
  const { api, ui } = collector();
  try {
    if (web) {
      const module: { default: Register } = await import(new URL(`${GAME}/ui.js`, pageUrl()).href);
      module.default(api);
    } else {
      const { Extensions } = await import("nsh/extensions");
      for (const { ok, id, error } of await Extensions.activate(api)) if (!ok) console.error(`${id}:`, error);
    }
  } catch (error) {
    console.error("the game's own screens did not load:", error);
  }
  return ui;
}

/** The page's address: the app runs in a frame of its own. */
function pageUrl(): string {
  const page = globalThis as unknown as { parent?: { location: { href: string } }; location: { href: string } };
  return (page.parent ?? page).location.href;
}
