// The timeline below the stage writes `animations/*.yaml`, and the stage shows the moment under its line.

import { expect, test } from "nsh/test";

import { openBible, openStudio, picture, until, windowed } from "./game";

const FILE = "animations/small_nod.yaml";

test("a movement is made, changed and taken back", async () => {
  const studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  const written = (wanted: (text: string) => boolean) =>
    until(app, async () => wanted((await studio.read(FILE).catch(() => "")).replaceAll("\r\n", "\n")));
  try {
    await app.waitFor("id:stage");
    await openBible(app, "Pictures");
    await app.press("label:New movement");
    await app.type("label:Title", "Small nod");
    await app.press("Create");
    await app.waitFor("id:timeline");
    await written((text) => text.includes("{ at: 0.2s, value: 0.03 }"));

    // A key where the line is, and then what it says.
    await app.press("label:Up and down, 3% at 0.20 s");
    await app.press("label:New key: Size");
    await app.waitFor("label:Size, 100% at 0.20 s");
    await app.clear("id:timeline >> label:Value");
    await app.type("id:timeline >> label:Value", "120");
    await app.keyboard.press("Enter");
    await app.waitFor("label:Size, 120% at 0.20 s");
    await written((text) => text.includes("{ at: 0.2s, value: 1.2 }"));

    await app.press("label:Repeats");
    await written((text) => text.startsWith("loop: true"));
    // It is taken back as everything is.
    await app.press("label:Size, 120% at 0.20 s");
    await app.keyboard.press("mod+z");
    await written((text) => !text.includes("loop"));
    if (await windowed(app, "the arrow keys on a key")) {
      await app.keyboard.press("ArrowRight");
      await written((text) => text.includes("{ at: 0.25s, value: 1.2 }"));
    }
    // With the mouse it goes along its lane, as far as its neighbors let it.
    await app.drag("label:/^Size, 120% at/", { x: 100, y: 0 });
    await written((text) => /scale:\n {4}- \{ at: 0\.(?!2s)\d+s, value: 1\.2 \}/.test(text));

    await app.press("label:Remove this key");
    await written((text) => !text.includes("scale"));
    await app.press("label:Close the movement");
    await app.waitUntil(() => !app.shows("id:timeline"));
  } finally {
    await studio.end();
  }
});

test("a line of the script leads to its movement, and the stage shows it", async () => {
  const studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  const SCENE = "scenes/ch01_post_office.scene.md";
  try {
    await app.waitFor("id:stage");
    const text = await studio.read(SCENE);
    await studio.write(SCENE, text.replace("\n**Rin** (smile): The register", "\n@animate rin bow\n\n**Rin** (smile): The register"));
    // The movement is still to be made, and its problem says so.
    await app.waitFor("Rin: bow");
    await app.press("Rin: bow");
    await app.press("label:Make this movement");
    await app.waitFor("id:timeline");
    expect(await studio.read("animations/bow.yaml")).toContain("tracks:");
    expect(app.shows("label:New key: Turn")).toBe(true);
    await app.press("label:Up and down, 3% at 0.20 s");
    // Somebody bows low enough to be seen.
    await app.press("label:New key: Turn");
    await app.clear("id:timeline >> label:Value");
    await app.type("id:timeline >> label:Value", "20");
    await app.keyboard.press("Enter");
    await app.waitFor("label:Turn, 20° at 0.20 s");
    // The stage shows this moment, and at the start how she stood before.
    await app.waitFor("label:/^Rin, (smile|normal)/");
    const box = () => app.layout("label:/^Rin, (smile|normal)/")!;
    const [low, start] = [box().y, app.press("label:To the start")];
    await start;
    expect(box().y).toBeLessThan(low);
    await app.press("label:Up and down, 3% at 0.20 s");
    await picture(app, "timeline");
  } finally {
    await studio.end();
  }
});

test("the problems show over a movement, which is as it was after them", async () => {
  const studio = await openStudio({ reducedMotion: true });
  const { app } = studio;
  try {
    await app.waitFor("id:stage");
    await openBible(app, "Pictures");
    await app.press("label:New movement");
    await app.type("label:Title", "Small nod");
    await app.press("Create");
    await app.waitFor("id:timeline");
    await app.press("label:Up and down, 3% at 0.20 s");
    await app.press("label:New key: Size");
    await app.press("label:Size, 100% at 0.20 s");
    const asked = [
      () => app.press("label:/missing assets$/"),
      () => app.keyboard.press("mod+shift+m"),
      async () => {
        await app.press("Export");
        await app.press("See which");
      },
    ];
    for (const ask of asked) {
      await ask();
      await app.waitFor("label:What to look at");
      expect(app.shows("id:timeline")).toBe(false);
      await app.press("Back to the movement");
      await app.waitFor("id:timeline");
      // The key is the chosen one still, and the line stands where it did.
      expect(app.value("id:timeline >> label:Value")).toBe("100");
      await app.waitFor("text:/^0.20/");
    }
    await picture(app, "motion-again");
    // At the smallest window as well there is room for the script above it.
    app.setViewport(1024, 640);
    await app.wait(100);
    const { y, height } = app.layout("id:timeline")!;
    expect(y + height <= 640).toBe(true);
    await app.keyboard.press("mod+shift+m");
    await app.waitFor("label:What to look at");
    await picture(app, "checks-small");
  } finally {
    await studio.end();
  }
});
