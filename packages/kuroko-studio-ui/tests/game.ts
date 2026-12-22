import { lstat, mkdir, readdir, readFile, rmdir, unlink, writeFile } from "fs/promises";
import { homedir, platform } from "os";
import { type App, open, type OpenOptions } from "nsh/test";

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
export const STARTER = slashes(import.meta.url).replace(/\/packages\/.*$/, "/templates/starter-game");

/** Opens the Studio with the starter game in a folder of its own. */
export async function openStudio(options: OpenOptions = {}): Promise<Opened> {
  const place = `${GAMES}/${crypto.randomUUID()}`;
  const folder = `${place}/lantern`;
  await copy(STARTER, folder);
  const studio = { recents: [{ folder, title: "Lantern Hill" }], scheme: options.colorScheme ?? "light" };
  const app = await open("../App.tsx", {
    platform: "windows",
    width: 1480,
    height: 920,
    ...options,
    storage: { studio: JSON.stringify(studio) },
  });
  await app.press("label:Open Lantern Hill");
  await app.waitFor("label:Find anything");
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

/** Waits for what has to be read from the disk. */
export async function until(app: App, done: () => Promise<boolean>): Promise<void> {
  for (let tries = 0; !(await done()); tries += 1) {
    if (tries === 100) throw new Error("it never happened");
    await app.wait(50);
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
