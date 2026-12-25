import { readdir } from "fs/promises";
import { expect, test } from "nsh/test";

import { openStudio, picture } from "./game";

type Layout = Record<string, { anchor?: string; offset?: [number, number]; width?: number }>;

test("the screens are arranged by hand", async () => {
  // Without a window, keys come to a view only as they do on Linux.
  const { app, read, end } = await openStudio({ reducedMotion: true, platform: "linux" });
  const layout = async () => (JSON.parse(await read("theme.json")) as { layout?: Layout }).layout;
  try {
    await app.press("Look");
    await app.press("Arrangement");
    await app.waitFor("label:In a wide window");
    await app.wait(800);
    await picture(app, "screens-title");

    // The title goes to the middle of the top, which catches it.
    const [title, wide] = [app.layout("label:Move: The title")!, app.layout("label:In a wide window")!];
    expect(title.width).toBeGreaterThan(0);
    const scale = wide.width / 1280;
    await app.drag("label:Move: The title", { x: 190 * scale, y: 60 * scale });
    const put = (await layout())!.title!;
    expect(put.anchor).toBe("top");
    await app.keyboard.press("Shift+ArrowRight");
    await app.wait(600);
    expect((await layout())!.title!.offset).toEqual([put.offset![0]! + 10, put.offset![1]!]);
    await app.keyboard.press("Control+z");
    expect((await layout())!.title).toEqual(put);
    await app.keyboard.press("Control+z");
    expect(await layout()).toBeUndefined();
    await app.keyboard.press("Control+Shift+z");
    expect((await layout())!.title).toEqual(put);

    await app.press("Dialogue");
    await app.wait(500);
    await app.press("label:Left");
    await app.wait(300);
    await picture(app, "screens-dialogue");
    expect((await layout())?.dialogue).toEqual({ anchor: "left" });

    await app.press("Choices");
    await app.wait(800);
    await picture(app, "screens-choices");
    await app.press("Menu");
    await app.wait(300);
    await app.press("Right");
    await picture(app, "screens-menu");
    expect((await layout())?.menu).toEqual({ anchor: "right" });

    await app.press("label:In the middle");
    await app.wait(300);
    expect((await layout())?.menu).toEqual({ anchor: "top" });
    await app.keyboard.press("Control+z");
    expect((await layout())?.menu).toEqual({ anchor: "right" });
  } finally {
    await end();
  }
});

test("a part is arranged in either window, and is still there when the game is opened again", async () => {
  const { app, folder, read, end } = await openStudio({ reducedMotion: true, platform: "linux" });
  const layout = async () => (JSON.parse(await read("theme.json")) as { layout?: Layout }).layout;
  const scenes = (await readdir(`${folder}/scenes`)).filter((name) => name.endsWith(".md"));
  const script = async () => Promise.all(scenes.map((name) => read(`scenes/${name}`)));
  const chosen = (name: string) => app.accessibility(`role:tab[${name}]`)?.selected === true;
  const [WIDE, UPRIGHT] = ["label:Move: The buttons", "label:Move in the upright window: The buttons"];
  try {
    const before = await script();
    await app.press("Look");
    await app.press("Arrangement");
    await app.waitFor("label:In an upright window");
    await app.wait(800);

    // The driver takes what a window clips by the size it is laid out in, not by the one it is drawn in. Here all of it counts.
    app.setViewport(4000, 1500);
    await app.wait(300);

    // Whichever window it is pressed in, its values are the ones beside it.
    expect(chosen("The title")).toBe(true);
    await app.press(UPRIGHT);
    await app.waitUntil(() => chosen("The buttons"));
    await app.press("label:Move: The title");
    await app.waitUntil(() => chosen("The title"));

    for (const [part, window, width] of [
      [WIDE, "label:In a wide window", 1280],
      [UPRIGHT, "label:In an upright window", 640],
    ] as const) {
      const scale = app.layout(window)!.width / width;
      await app.drag(part, { x: 0, y: -40 * scale });
      const put = (await layout())!.title_menu!;
      expect(put.anchor).toBe("bottom-left");
      expect(put.offset![1]).toBe(96);
      // What was not moved is as it was.
      expect(put.offset![0]).toBe(72);
      await app.keyboard.press("Shift+ArrowUp");
      await app.wait(600);
      const nudged = { ...put, offset: [put.offset![0], put.offset![1] + 10] };
      expect((await layout())!.title_menu).toEqual(nudged);
      await app.press("label:The buttons: as the player has it");
      expect((await layout())?.title_menu).toBeUndefined();
      expect(app.shows("label:The buttons: as the player has it")).toBe(false);
      await app.keyboard.press("Control+z");
      expect((await layout())!.title_menu).toEqual(nudged);
      await app.keyboard.press("Control+z");
      expect((await layout())!.title_menu).toEqual(put);
      await app.keyboard.press("Control+Shift+z");
      expect((await layout())!.title_menu).toEqual(nudged);
      await picture(app, width === 640 ? "screens-upright" : "screens-wide");
      await app.press("label:The buttons: as the player has it");
      expect((await layout())?.title_menu).toBeUndefined();
    }

    // It is caught by the side of the title, and by nothing once that is off.
    const [title, buttons] = [app.layout("label:Move: The title")!, app.layout(WIDE)!];
    const scale = app.layout("label:In a wide window")!.width / 1280;
    const way = (title.x + title.width - buttons.x - buttons.width + 4) * scale;
    await app.drag(WIDE, { x: way, y: 0 });
    const caught = (await layout())!.title_menu!;
    await app.keyboard.press("Control+z");
    await app.press("label:Hold on to middles and to other parts");
    await app.drag(WIDE, { x: way, y: 0 });
    const free = (await layout())!.title_menu!;
    expect(Math.abs(free.offset![0] - caught.offset![0])).toBe(4);
    await picture(app, "screens-caught");

    // As large as it is, and as players see it.
    app.setViewport(1480, 920);
    await app.press("role:tab[Actual size]");
    await app.waitUntil(() => Math.round(app.layout("label:In a wide window")!.width) === 1280);
    await app.press("role:tab[Fit]");
    await app.press("label:Only what players see");
    await app.waitUntil(() => !app.shows("label:Move: The title"));
    await app.press("label:Only what players see");
    await app.waitFor("label:Move: The title");

    const kept = await layout();
    await app.press("The Last Lamp on Lantern Hill");
    await app.press("Close the game");
    await app.waitFor("New game");
    await app.press("label:Open The Last Lamp on Lantern Hill");
    await app.press("Look");
    await app.press("Arrangement");
    await app.waitFor("label:Move: The title");
    await app.press("The buttons");
    await app.waitFor("label:The buttons: as the player has it");
    expect(await layout()).toEqual(kept);
    expect(await script()).toEqual(before);
  } finally {
    await end();
  }
});
