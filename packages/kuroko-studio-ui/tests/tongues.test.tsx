import { type AccessibilityNode, afterAll, beforeAll, expect, test } from "nsh/test";

import { TABLES } from "../src/words";
import { type Opened, openStudio, picture } from "./game";

let studio: Opened;

beforeAll(async () => {
  studio = await openStudio({ reducedMotion: true }, { language: "zh-CN", problems: true });
});
afterAll(() => studio.end());

/** `words` of Studio's in Chinese. */
const t = (words: string) => TABLES["zh-CN"][words]!;

/** What is the same in every language: names, units, keys, and what files and scripts write. */
const NAMES =
  /^(Kuroko|Studio|Inochi|Live|Spine|Windows|macOS|Mac|Linux|WebP|itch\.io|WGSL|PSD|PO|ID|zip|kuroko\.json|English|Tab|Esc|Alt|Delete|Page|Up|Ctrl|Shift|Enter|F\d*|Z|K|B|M|S|pt|px|ms|kB|MB|KRK|E|W|x|y|rgba|smile|persistent\.name|name|casual|uniform|standing|arms_crossed|body|outfits|faces|\.md|\.txt)$/;

/** Everything that a person can read or hear now. */
function said(): Set<string> {
  const words = new Set(studio.app.texts());
  const walk = (node: AccessibilityNode) => {
    for (const text of [node.label, node.description, node.value]) if (text) words.add(text);
    node.children.forEach(walk);
  };
  walk(studio.app.accessibility()!);
  return words;
}

test("no word of Studio's is left in English", async () => {
  const { app } = studio;
  // The game may say what it likes.
  const files = ["kuroko.json", "characters/rin.yaml", "characters/haru.yaml", "scenes/ch01_post_office.scene.md", "scenes/ch02_dusk.scene.md"];
  const game = (await Promise.all(files.map(studio.read))).join("\n").toLowerCase();
  const left = new Map<string, string>();
  const look = async (where: string) => {
    await app.wait(100);
    for (const text of said()) {
      const parts = text.replace(/(assets|characters|scenes|dist)\/[\w/.]*|#[\da-f]{6}/g, "").match(/[A-Za-z.][A-Za-z_.]*/g) ?? [];
      if (parts.some((part) => /[A-Za-z]/.test(part) && !NAMES.test(part) && !game.includes(part.toLowerCase()))) left.set(text, where);
    }
  };
  const open = async (...ways: string[]) => {
    for (const way of ways) {
      try {
        await app.press(way);
      } catch (error) {
        throw new Error(`${ways.join(" > ")}: ${String(error).slice(0, 300)}`);
      }
      await look(ways.join(" > "));
    }
  };
  const close = () => app.keyboard.press("Escape");

  await open(`label:${t("Scenes")}`, `text:/^${t("Missing files")}/`);
  await open(`label:${t("New scene")}`);
  await close();
  await open("The Last Lamp on Lantern Hill");
  await close();
  await open(`label:${t("Find anything")}`);
  await close();
  await open(t("Share"));
  await close();
  await open(`label:${t("Ways to play")}`);
  await close();
  await open(`label:${t("Cast")}`, "Rin");
  await open(`label:${t("Pictures")}`);
  await open(`label:${t("Sound")}`);
  await open(`label:${t("Notes")}`);
  await open(`label:${t("Variables")}`, `label:${t("New variable")}`);
  await close();
  await open(`label:${t("Look")}`, t("Title screen"), t("Arrangement"), t("Dialogue"), t("Choices"), t("Menu"), t("Values on screen"), t("Reading again"));
  await open(`label:${t("Languages")}`, `label:${t("Add a language")}`);
  await close();
  await open(t("Story map"), t("Write"));
  await picture(app, "studio-zh");
  expect([...left]).toEqual([]);
});

test("another language is taken at once, and kept", async () => {
  const { app } = studio;
  await app.press("The Last Lamp on Lantern Hill");
  await app.press(t("Studio's language"));
  await app.press("日本語");
  await app.waitFor(TABLES.ja["Write"]!);
  expect(JSON.parse(app.storage()["studio"]!).language).toBe("ja");
  await picture(app, "studio-ja");
});
