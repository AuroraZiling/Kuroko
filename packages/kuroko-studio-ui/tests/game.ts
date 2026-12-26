import { createHash } from "crypto";
import { lstat, mkdir, readdir, readFile, rmdir, unlink, writeFile } from "fs/promises";
import { homedir, platform } from "os";
import { fileURLToPath } from "url";
import { type AccessibilityNode, type App, open, type OpenOptions } from "nsh/test";

import { type Language, TABLES } from "../src/words";

export interface Opened {
  app: App;
  /** The game's folder, with forward slashes. */
  folder: string;
  /** What is on disk. */
  read: (file: string) => Promise<string>;
  /** Changes a file as another program does. */
  write: (file: string, text: string) => Promise<void>;
  /** Closes the app and throws the game away. */
  end: () => Promise<void>;
}

export const slashes = (path: string) => path.replaceAll("\\", "/");
/** The one place tests write in: `nsh.json` grants it. */
export const GAMES = `${slashes(homedir())}/${platform() === "windows" ? "AppData/Local/Temp" : ".cache"}/kuroko-studio`;
const REPOSITORY = slashes(fileURLToPath(import.meta.url)).replace(/\/packages\/.*$/, "");
export const STARTER = `${REPOSITORY}/templates/starter-game`;
export const EMPTY = `${REPOSITORY}/templates/empty-game`;
export const BAND = `${REPOSITORY}/examples/midnight-band`;

/** Pictures that the player is tested with. */
export const PICTURES = `${REPOSITORY}/packages/kuroko-player-ui/tests/stage`;

/** Somebody drawn in layers: outfits and faces in folders, packed as Photoshop does. */
export const DRAWING = `${REPOSITORY}/packages/kuroko-studio-ui/tests/pictures/Mio.psd`;

/** Two colors, one after the other, a second and a half each. */
export const CLIP = `${REPOSITORY}/packages/kuroko-studio-ui/tests/pictures/change.mp4`;

/** Somebody who is a model of Inochi2D: `kuroko_model::sample`, with its picture as a PNG. */
export const DOLL = `${PICTURES}/doll.inp`;

/**
 * Opens the Studio. Where nothing is drawn it has a clock of its own, on which transitions, delays and `app.wait` take no
 * time. What the computer does at its own pace needs `pause` or `until`: noticing a changed file, playing a sound.
 */
export async function openApp(options: OpenOptions = {}): Promise<App> {
  // The tests press English words, whatever the computer speaks.
  const storage = { studio: JSON.stringify({ language: "en" }), ...options.storage };
  const all: OpenOptions = { platform: "windows", width: 1480, height: 920, ...options, storage };
  const quick = await open("../App.tsx", { ...all, clock: {} });
  if (!(await picture(quick, "window"))) return quick;
  quick.dispose();
  return open("../App.tsx", all);
}

/** Lets the computer have `ms` milliseconds, and the app as well. */
export async function pause(app: App, ms: number): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, ms));
  await app.wait(ms);
}

/** What Studio remembers of the last time. */
export type KeptSettings = { language?: Language; recents?: { folder: string; title: string }[]; [name: string]: unknown };

/** Opens the Studio with the starter game in a folder of its own. */
export const openStudio = (options: OpenOptions = {}, kept: KeptSettings = {}): Promise<Opened> => openCopy(STARTER, "Lantern Hill", options, kept);

/** Opens it with an empty game: one scene, nobody in it, and no file of its own. */
export const openEmpty = (options: OpenOptions = {}, kept: KeptSettings = {}): Promise<Opened> => openCopy(EMPTY, "Untitled", options, kept);

/** Opens it with the example, which is as long as a game is, and all of it in Chinese as well. */
export const openBand = (options: OpenOptions = {}, kept: KeptSettings = {}): Promise<Opened> => openCopy(BAND, "Midnight Band", options, kept);

/** Copies `game` into a folder of its own, in a `place` to be cleared. */
export async function copied(game: string): Promise<{ place: string; folder: string }> {
  const place = `${GAMES}/${crypto.randomUUID()}`;
  await copy(game, `${place}/game`);
  return { place, folder: `${place}/game` };
}

/** Opens the Studio with a copy of `game`, whose title ends with `title`. */
async function openCopy(game: string, title: string, options: OpenOptions, kept: KeptSettings): Promise<Opened> {
  const { place, folder } = await copied(game);
  const recents = [{ folder, title }, ...(kept.recents ?? [])];
  const studio: { language: Language; [name: string]: unknown } = { scheme: options.colorScheme ?? "light", language: "en", ...kept, recents };
  const t = (words: string) => (studio.language === "en" ? words : TABLES[studio.language][words]!);
  const app = await openApp({ ...options, storage: { ...options.storage, studio: JSON.stringify(studio) } });
  await app.press(`label:/^${t("Open %{title}").replace("%{title}", ` ?${title}`)}$/`);
  await app.waitFor(`label:${t("Find anything")}`);
  return {
    app,
    folder,
    read: async (file) => (await readFile(`${folder}/${file}`, "utf8")).replaceAll("\r\n", "\n"),
    write: async (file, text) => writeFile(`${folder}/${file}`, text),
    end: () => {
      app.dispose();
      return clear(place);
    },
  };
}

/** Keeps a picture of the window in `.nsh/shots`; whether there is a window. A run without `--target` has none. */
export async function picture(app: App, name: string): Promise<boolean> {
  try {
    await app.screenshot(`.nsh/shots/${name}.png`);
    return true;
  } catch (error) {
    if (!String(error).includes("needs a real platform")) throw error;
    return false;
  }
}

/** Opens a part of the Bible. */
export async function openBible(app: App, part: string): Promise<void> {
  await app.press("Bible");
  await app.press(part);
}

/** What the stage beside the script says. */
export function said(app: App): string {
  const words = (node: AccessibilityNode): string => `${node.name} ${node.children.map(words).join(" ")}`;
  const stage = app.accessibility("id:stage");
  return stage === null ? "" : words(stage);
}

/** Goes on, line by line, until the stage says `text`. */
export async function leadTo(app: App, text: string): Promise<void> {
  for (let step = 0; step < 12; step++) {
    if (said(app).includes(text)) return;
    await app.press("label:On to the next line");
    await app.wait(60);
  }
  throw new Error(`the stage never said ${text}, but ${said(app)}`);
}

/** Opens the game in a window of its own. The first time packages the player, which takes minutes. */
export async function ownWindow(app: App, from: "title" | "line"): Promise<void> {
  await app.press("label:Ways to play");
  await app.press(`label:/^In a window of its own, from ${from === "title" ? "the title" : "this line"}/`);
  await gameThere(app);
}

/** Waits until the game plays in its own window. Getting that ready takes minutes, or no time at all once the player is packaged. */
export async function gameThere(app: App): Promise<void> {
  const [there, failed] = ["The game plays in a window of its own", "The game was not started"];
  await app.waitUntil(() => app.shows(there) || app.shows(failed), { timeout: 600000 });
  if (!app.shows(there)) throw new Error(`the game was not started; on screen: ${app.texts().join(", ")}`);
}

/** Waits for what the computer does at its own pace, as what has to be read from the disk. */
export async function until(app: App, done: () => boolean | Promise<boolean>): Promise<void> {
  for (let tries = 0; !(await done()); tries += 1) {
    if (tries === 200) throw new Error("it never happened");
    await pause(app, 25);
  }
}

/** A double click. */
export async function twice(app: App, selector: string): Promise<void> {
  await app.press(selector);
  await app.press(selector);
}

/** Whether a test can go on that needs what only a window has. */
export async function windowed(app: App, what: string): Promise<boolean> {
  const there = await picture(app, "window");
  if (!there) console.log(`not tested without a window (--target windows): ${what}`);
  return there;
}

/** Files of the writer's, by their names, as the file manager drops them. They lie beside the game and go with `clear`. */
export async function drawnAs(folder: string, files: { readonly [name: string]: string }): Promise<string[]> {
  await mkdir(folder, { recursive: true });
  for (const [name, from] of Object.entries(files)) await writeFile(`${folder}/${name}`, await readFile(from));
  return Object.keys(files).map((name) => `file:///${folder}/${encodeURIComponent(name)}`);
}

/** What is in the files below `folder`, but for what Studio keeps for itself: a string for each, another one for another content. */
export async function contents(folder: string): Promise<{ [file: string]: string }> {
  const all: { [file: string]: string } = {};
  const look = async (inside: string) => {
    for (const name of await readdir(`${folder}/${inside}`)) {
      const file = `${inside}${name}`;
      if (name.startsWith(".")) continue;
      if ((await lstat(`${folder}/${file}`)).isDirectory()) await look(`${file}/`);
      else all[file] = createHash("sha256").update(await readFile(`${folder}/${file}`)).digest("hex");
    }
  };
  await look("");
  return all;
}

/** Removes a folder that a closed app was working in: it lets go of the index a moment later. */
export async function clear(folder: string): Promise<void> {
  for (let tries = 0; ; tries += 1) {
    try {
      return await remove(folder);
    } catch (error) {
      if (tries === 20) throw error;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
}

async function copy(from: string, to: string): Promise<void> {
  if (!(await lstat(from)).isDirectory()) return writeFile(to, await readFile(from));
  await mkdir(to, { recursive: true });
  // What the player was built into is not part of the game.
  const names = (await readdir(from)).filter((name) => name !== ".kuroko" && name !== ".cache");
  for (const name of names) await copy(`${from}/${name}`, `${to}/${name}`);
}

async function remove(path: string): Promise<void> {
  if (!(await lstat(path)).isDirectory()) return unlink(path);
  for (const name of await readdir(path)) await remove(`${path}/${name}`);
  await rmdir(path);
}
