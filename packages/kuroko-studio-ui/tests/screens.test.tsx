import { expect, test } from "nsh/test";

import { openStudio, picture } from "./game";

test("the screens are arranged by hand", async () => {
  // Without a window, keys come to a view only as they do on Linux.
  const { app, read, end } = await openStudio({ reducedMotion: true, platform: "linux" });
  const layout = async () => (JSON.parse(await read("theme.json")) as { layout?: Record<string, { anchor?: string; offset?: number[]; width?: number }> }).layout;
  try {
    await app.press("label:Look");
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
