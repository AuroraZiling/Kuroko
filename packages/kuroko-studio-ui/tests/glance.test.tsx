import { afterEach, expect, test } from "nsh/test";

import { type Opened, openBand, openStudio, picture, windowed } from "./game";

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

test("below the stage there is only what the form above it has not", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  const DETAILS = "label:Details";
  // Narration with nobody there takes one row. What is behind it is changed right there.
  await app.press("text:/^You had to read it twice/");
  await app.waitFor(`${DETAILS} >> text:Narration`);
  expect(app.shows(`${DETAILS} >> text:Nobody is there`)).toBe(true);
  expect(app.count(`${DETAILS} >> text:People`)).toBe(0);
  expect(app.shows("label:Picture behind everyone")).toBe(true);
  expect(app.shows(`${DETAILS} >> text:Transition`)).toBe(true);

  // Closed, the summary has what the form of the line has not: where they stand, and before what.
  await app.press("text:/^You're early/");
  await app.waitFor("label:On the stage: Sena: Far right · studio clear");
  await app.press("label:/^On the stage: /");
  await app.waitFor("label:Sena: place");
  expect(app.count("label:Sena: expression")).toBe(0);
  expect(app.count("label:Expression")).toBe(1);

  // It stays open, and the form of the picture is the only one that asks for it.
  await app.press("label:/^Background.*studio clear/");
  await app.waitFor("label:File");
  expect(app.count("label:Picture behind everyone")).toBe(0);
  expect(app.count(`${DETAILS} >> text:Transition`)).toBe(1);
  await app.press("label:On the stage: From this line on.");
  await app.waitFor("label:On the stage: Nobody is there");

  // Whatever an option has of its own is seen without opening anything.
  await app.press("label:/^The Third Night, /");
  await app.press("text:/^Climb the mast with Sena/");
  await app.waitFor("Option: Climb the mast with Sena, and see the eleven harbors");
  expect(app.shows("label:Off if: trust.sena is less than 3")).toBe(true);
  await app.waitFor("label:On the stage: Sena: Far right · studio clear");
});

test("the form beside the script stays in a small window", async () => {
  studio = await openBand({ reducedMotion: true, width: 1024, height: 640 });
  const { app } = studio;
  await app.press("label:/^The Third Night, /");
  await app.press("text:/^Climb the mast with Sena/");
  await app.keyboard.press("mod+shift+b");
  await app.waitUntil(() => !app.shows("id:stage"));
  await app.keyboard.press("mod+enter");
  await app.waitFor("label:Leads to");
  await app.wait(300);
  await picture(app, "beside-small");
  const popup = app.layout("id:form-beside")!;
  expect(popup.y).toBeGreaterThanOrEqual(8);
  expect(popup.y + popup.height).toBeLessThanOrEqual(632);
  // Escape leads back into the words, and there is one form again with the stage.
  await app.keyboard.press("Escape");
  await app.waitUntil(() => app.count("label:Leads to") === 0);
  await app.keyboard.press("mod+shift+b");
  await app.waitFor("id:stage");
  expect(app.count("label:Leads to")).toBe(1);
});

test("each distance of a part goes back by itself, and looking writes nothing", async () => {
  studio = await openStudio({ reducedMotion: true });
  const { app, read } = studio;
  const before = await read("theme.json");
  await app.press("Look");
  await app.press("Arrangement");
  await app.waitFor("label:In a wide window");
  await app.waitFor("Wide, larger");
  const width = () => app.layout("label:In a wide window")!.width;
  const both = width();
  await app.press("Wide, larger");
  await app.waitUntil(() => app.count("label:In an upright window") === 0);
  expect(width()).toBeGreaterThan(both);
  // By itself it is as large as it can be: there is nothing to say.
  expect(app.shows("Wide, larger")).toBe(false);
  await app.press("role:tab[Both]");
  await app.press("Upright, larger");
  await app.waitUntil(() => app.count("label:In a wide window") === 0);
  await app.press("role:tab[Both]");
  await app.press("role:tab[Actual size]");
  await app.press("role:tab[Fit]");
  await app.press("label:Only what players see");
  await app.press("label:Only what players see");
  await app.keyboard.press("mod+s");
  await app.wait(100);
  expect(await read("theme.json")).toBe(before);

  const layout = async () => {
    await app.keyboard.press("mod+s");
    await app.wait(100);
    return JSON.parse(await read("theme.json")).layout?.title;
  };
  await app.clear("label:From the left");
  await app.type("label:From the left", "100");
  await app.keyboard.press("Enter");
  await app.clear("label:From the top");
  await app.type("label:From the top", "40");
  await app.keyboard.press("Enter");
  expect(await layout()).toEqual({ anchor: "top-left", offset: [100, 40] });
  await app.press("label:From the left: as it would be");
  expect(await layout()).toEqual({ anchor: "top-left", offset: [72, 40] });
  // With the last of them there is nothing left that the game has of its own.
  await app.press("label:From the top: as it would be");
  expect(await layout()).toBeUndefined();
  expect(app.count("label:The title: as the player has it")).toBeLessThan(2);
});

test("a search that finds nothing leads back to everything", async () => {
  studio = await openBand({ reducedMotion: true });
  const { app } = studio;
  await app.press("role:tab[Assets]");
  await app.type("label:Find something to put in", "zzz");
  await app.waitFor("Nothing is called that.");
  // The game has files: nothing asks for some.
  expect(app.shows("Bring some in")).toBe(false);
  await app.press("Clear the search");
  await app.waitFor("text:Backgrounds");
  expect(app.shows("Clear the search")).toBe(false);
  expect(app.value("label:Find something to put in")).toBe("");
});
