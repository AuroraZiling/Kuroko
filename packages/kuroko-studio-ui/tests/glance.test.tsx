import { afterEach, expect, test } from "nsh/test";

import { type Opened, openBand, windowed } from "./game";

let studio: Opened;
afterEach(() => studio.end());

test("the outline tells a scene from its parts, and where the caret is", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  await app.waitFor("text:/^The last bus leaves/");
  // What a sign means is said as well. The number at the end is how many lines there are.
  expect(app.count("label:The First Night, 61 lines, The story starts here")).toBe(1);
  await app.press("label:/^The Third Night, /");
  await app.waitFor("text:/^One Night Left/");
  expect(app.count("label:Dead Air, 6 lines, Ending")).toBe(1);
  // One row is chosen: the part at the caret, and not its scene as well.
  await app.press("text:/^Tomorrow's the last one/");
  await app.waitUntil(() => app.accessibility("label:One Night Left, 3 lines")!.selected === true);
  expect(app.accessibility("label:/^The Third Night, /")!.selected).not.toBe(true);
  // Counts stand under each other, whatever is told before them.
  const end = (row: string) => {
    const at = app.layout(row)!;
    return at.x + at.width;
  };
  expect(end("label:Dead Air, 6 lines, Ending >> text:6")).toBe(end("label:One Night Left, 3 lines >> text:3"));
  expect(end("label:Dead Air, 6 lines, Ending >> text:6")).toBe(end("label:/^The Third Night, / >> text:39"));
  // A title that is cut short is there as a whole under the pointer.
  await app.hover("label:/^Past the End of the Dial, /");
  await app.waitUntil(() => app.count("text:Past the End of the Dial") === 2);
  await app.hover("label:/^boxes, /");
  await app.waitUntil(() => app.count("text:Past the End of the Dial") === 1);
  // One that is not says nothing twice. Without a window every line is as wide as its room, so none can be told to fit.
  if (!(await windowed(app, "a title with room for all of it"))) return;
  await app.hover("label:/^The Halcyon, /");
  await app.wait(300);
  const titles = app.count("text:boxes");
  await app.hover("label:/^boxes, /");
  await app.wait(900);
  expect(app.count("text:boxes")).toBe(titles);
});
