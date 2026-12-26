import { readdir } from "fs/promises";
import { expect, test } from "nsh/test";

import { openBible, openStudio, pause, picture, until } from "./game";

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

/** How long the arrow keys rest before the theme is written, and more. */
const RESTED = 600;

for (const [name, move, window, width] of [
  ["a wide", "label:Move: The title", "label:In a wide window", 1280],
  ["an upright", "label:Move in the upright window: The title", "label:In an upright window", 640],
] as const) {
  test(`what was moved last in ${name} window is taken back first, however soon`, async () => {
    const { app, read, write, end } = await openStudio({ reducedMotion: true, platform: "linux" });
    const theme = () => read("theme.json");
    const title = async () => (JSON.parse(await theme()) as { layout?: Layout }).layout?.title;
    /** The two distances beside the windows, which are what the theme says. */
    const fields = () => ["label:/^From the (left|right)|^Off the middle/", "label:/^From the (top|bottom)/"].map((field) => Number(app.value(field)));
    try {
      const before = await theme();
      await app.press("Look");
      await app.press("Arrangement");
      await app.waitFor(window);
      await app.wait(800);
      const scale = app.layout(window)!.width / width;
      await app.press("label:Hold on to middles and to other parts");
      await app.drag(move, { x: 30 * scale, y: -40 * scale });
      const [dragged, put] = [await theme(), (await title())!];
      expect(dragged).not.toBe(before);

      // Before the keys rest: the step goes, and nothing brings it back.
      await app.keyboard.press("Shift+ArrowUp");
      expect(await theme()).toBe(dragged);
      await app.keyboard.press("Control+z");
      expect(await theme()).toBe(dragged);
      await app.wait(RESTED);
      expect(await theme()).toBe(dragged);
      expect(fields()).toEqual(put.offset!.map(Math.round));
      await app.keyboard.press("Control+z");
      expect(await theme()).toBe(before);
      await app.wait(RESTED);
      expect(await theme()).toBe(before);
      // Both are done again, one after the other.
      await app.keyboard.press("Control+Shift+z");
      expect(await theme()).toBe(dragged);
      await app.keyboard.press("Control+Shift+z");
      const nudged = (await title())!;
      expect(Math.abs(nudged.offset![1] - put.offset![1])).toBe(10);
      expect(nudged.offset![0]).toBe(put.offset![0]);
      expect(fields()).toEqual(nudged.offset!.map(Math.round));

      // What is chosen or saved in between, or another workspace, comes after it as well.
      for (const go of [() => app.press("role:tab[The buttons]"), () => app.keyboard.press("mod+s"), () => app.keyboard.press("mod+1")]) {
        const last = await theme();
        await app.press(move);
        await app.keyboard.press("Shift+ArrowUp");
        await go();
        const now = await theme();
        expect(now).not.toBe(last);
        await app.wait(RESTED);
        expect(await theme()).toBe(now);
      }
      await app.press("Look");

      // Somebody else changes the theme while a step still waits: both are in it.
      await app.press(move);
      const last = (await title())!;
      await app.keyboard.press("Shift+ArrowDown");
      await write("theme.json", (await theme()).replace('"accent": "#f59e0b"', '"accent": "#3366cc"'));
      await pause(app, RESTED);
      expect(JSON.parse(await theme()).tokens.accent).toBe("#3366cc");
      expect(Math.abs((await title())!.offset![1] - last.offset![1])).toBe(10);
      await app.keyboard.press("Control+z");
      expect(JSON.parse(await theme()).tokens.accent).toBe("#3366cc");
      expect(await title()).toEqual(last);
    } finally {
      await end();
    }
  });
}

test("a movement that is open in the script is not what Look takes back", async () => {
  const { app, read, end } = await openStudio({ reducedMotion: true, platform: "linux" });
  const MOVEMENT = "animations/small_nod.yaml";
  try {
    const before = await read("theme.json");
    await openBible(app, "Pictures");
    await app.press("label:New movement");
    await app.type("label:Title", "Small nod");
    await app.press("Create");
    await app.waitFor("id:timeline");
    await app.press("label:Repeats");
    await until(app, async () => (await read(MOVEMENT).catch(() => "")).startsWith("loop: true"));
    const movement = await read(MOVEMENT);
    // Nothing was changed here yet: there is nothing to take back.
    await app.keyboard.press("mod+4");
    await app.waitFor("label:Paper");
    await app.keyboard.press("mod+z");
    await app.wait(200);
    expect(await read(MOVEMENT)).toBe(movement);
    // In the script it is the one that is meant.
    await app.keyboard.press("mod+1");
    await app.waitFor("id:timeline");
    await app.press("label:Up and down, 3% at 0.20 s");
    await app.keyboard.press("mod+z");
    await until(app, async () => !(await read(MOVEMENT)).includes("loop"));
    const back = await read(MOVEMENT);
    await app.keyboard.press("mod+4");
    await app.press("label:Paper");
    await app.wait(200);
    expect(await read("theme.json")).not.toBe(before);
    await app.keyboard.press("mod+z");
    expect(await read("theme.json")).toBe(before);
    await app.keyboard.press("mod+z");
    expect(await read(MOVEMENT)).toBe(back);
  } finally {
    await end();
  }
});

// Somebody else may write into the theme while a part is on its way. What the writer moves goes into it, and nothing else.

const TITLE = { wide: ["label:Move: The title", "label:In a wide window", 1280], upright: ["label:Move in the upright window: The title", "label:In an upright window", 640] } as const;

/** Opens Arrangement with the title at a place of its own. */
async function atTitle(way: keyof typeof TITLE) {
  const studio = await openStudio({ reducedMotion: true, platform: "linux" });
  const { app, read, write } = studio;
  const [move, window, width] = TITLE[way];
  await app.press("Look");
  await app.press("Arrangement");
  await app.waitFor(window);
  await app.wait(800);
  await app.press("label:Hold on to middles and to other parts");
  const scale = app.layout(window)!.width / width;
  await app.drag(move, { x: 30 * scale, y: way === "wide" ? 32 * scale : -40 * scale });
  const theme = async () => JSON.parse(await read("theme.json")) as { layout?: Layout };
  /** Changes the title in the file as another program does, and waits until Studio has seen it. */
  const elsewhere = async (change: object) => {
    const now = await theme();
    await write("theme.json", `${JSON.stringify({ ...now, layout: { ...now.layout, title: { ...now.layout?.title, ...change } } }, null, 2)}\n`);
    await pause(app, 300);
  };
  return { ...studio, move, elsewhere, title: async () => (await theme()).layout?.title };
}

for (const way of ["wide", "upright"] as const) {
  test(`what somebody else gave the title meanwhile stays with it, in the ${way} window`, async () => {
    const { app, move, title, elsewhere, end } = await atTitle(way);
    try {
      const put = (await title())!;
      expect(put.offset).toBeDefined();
      await app.press(move);
      await app.keyboard.press("Shift+ArrowDown");
      await elsewhere({ width: 620 });
      await app.wait(RESTED);
      const moved = (await title())!;
      expect(moved.width).toBe(620);
      expect(Math.abs(moved.offset![1] - put.offset![1])).toBe(10);
      await app.keyboard.press("Control+z");
      expect(await title()).toEqual({ ...put, width: 620 });
      await app.keyboard.press("Control+Shift+z");
      expect(await title()).toEqual(moved);
      // Also before the keys rest, and also what was done before the other program came.
      await app.press(move);
      await app.keyboard.press("Shift+ArrowDown");
      await elsewhere({ width: 640 });
      await app.keyboard.press("Control+z");
      expect(await title()).toEqual({ ...moved, width: 640 });
      await app.keyboard.press("Control+z");
      expect(await title()).toEqual({ ...put, width: 640 });
      await app.keyboard.press("Control+z");
      expect((await title())!.offset).toBeUndefined();
      expect((await title())!.width).toBe(640);
      for (const _ of [1, 2]) await app.keyboard.press("Control+Shift+z");
      expect(await title()).toEqual({ ...moved, width: 640 });
      await app.wait(RESTED);
      await app.press("The Last Lamp on Lantern Hill");
      await app.press("Close the game");
      await app.waitFor("New game");
      await app.press("label:Open The Last Lamp on Lantern Hill");
      await app.waitFor("Look");
      expect(await title()).toEqual({ ...moved, width: 640 });
    } finally {
      await end();
    }
  });
}

test("a title that is made wider leaves alone where somebody else put it", async () => {
  const { app, move, title, elsewhere, end } = await atTitle("wide");
  try {
    const put = (await title())!;
    await app.press(move);
    for (const _ of [1, 2]) await app.keyboard.press("Control+Shift+ArrowLeft");
    await elsewhere({ offset: [140, 90] });
    await app.wait(RESTED);
    const pulled = (await title())!;
    expect(pulled).toEqual({ ...put, offset: [140, 90], width: 740 });
    await app.keyboard.press("Control+z");
    expect(await title()).toEqual({ anchor: put.anchor, offset: [140, 90] });
    await app.keyboard.press("Control+Shift+z");
    expect(await title()).toEqual(pulled);
  } finally {
    await end();
  }
});

test("where two change the same of a part, the writer says whose it is to be", async () => {
  const { app, move, title, elsewhere, end } = await atTitle("wide");
  const asked = "text:/has 40, 20 for The title \\(offset\\) now/";
  try {
    const put = (await title())!;
    const nudge = async () => {
      await app.press(move);
      await app.keyboard.press("Shift+ArrowDown");
      await elsewhere({ offset: [40, 20] });
      await app.wait(RESTED);
      await app.waitFor(asked);
      expect((await title())!.offset).toEqual([40, 20]);
    };
    await nudge();
    await picture(app, "screens-asked");
    await app.press("Take theirs");
    await app.wait(RESTED);
    expect((await title())!.offset).toEqual([40, 20]);
    // What was done before is not taken back over it without asking either.
    await app.keyboard.press("Control+z");
    await app.waitFor("Take it back all the same");
    await app.keyboard.press("escape");
    expect((await title())!.offset).toEqual([40, 20]);

    await elsewhere(put);
    await nudge();
    await app.press("Keep mine");
    expect((await title())!.offset).toEqual([put.offset![0], put.offset![1] + 10]);
    await app.keyboard.press("Control+z");
    expect((await title())!.offset).toEqual([40, 20]);

    // The same of a number that is being typed.
    const field = "label:/^From the (top|bottom)/";
    await app.press(field);
    await app.clear(field);
    await app.type(field, "77");
    await elsewhere({ offset: [40, 25] });
    await app.keyboard.press("tab");
    await app.waitFor("Keep mine");
    expect((await title())!.offset).toEqual([40, 25]);
    await app.press("Take theirs");
    expect((await title())!.offset).toEqual([40, 25]);
    expect(Number(app.value(field))).toBe(25);
  } finally {
    await end();
  }
});
