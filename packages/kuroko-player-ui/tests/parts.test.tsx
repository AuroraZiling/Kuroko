import { type App, expect, open, test } from "nsh/test";

const SCENE = `
**Rin**: The first line, with {color=#ff0000}red{/color} in it.

**Rin**: Which one?

@choice
- The red one -> @set love += 2; @jump #red
- The locked one [disabled_if: love < 5, hint: "Not yet"] -> @jump #red
- The blue one -> @jump #blue

## red
You took the red one.

@set persistent.cleared = true

@ending good "Red Ending"

## blue
You took the blue one.

@ending bad "Blue Ending"
`;

const MANIFEST = { persistent_variables: { cleared: { type: "bool", default: false } } };

async function play(params: object): Promise<App> {
  return open("./game.tsx", {
    clock: {},
    platform: "windows",
    width: 1280,
    height: 720,
    host: { params: { scene: SCENE, manifest: MANIFEST, ...params } },
  });
}

/** Reads the line to its end with a click on the stage, and goes on with another. */
async function next(app: App): Promise<void> {
  await app.clock!.runFor(4000);
  await app.press("id:player", { position: { x: 640, y: 200 } });
  await app.clock!.runFor(400);
}

test("a game brings its own title, dialogue, choices and values", async () => {
  const app = await play({ parts: true });
  await app.waitFor("~ Test Game 1.0.0 ~");
  await app.waitFor("Welcome");
  expect(app.shows("label:own continue")).toBe(false);
  await app.press("label:own start");
  await app.waitFor("own love 0 of 1280, Love 0");
  await app.waitFor("text:/^Rin \\(speaking/");
  await app.waitFor("label:The first line, with red in it.");
  await app.clock!.runFor(4000);
  await app.waitFor("Rin (over, 31)");
  await app.waitFor("new, 1");
  // A press on the box itself reads on, as one on the stage does.
  await app.press("id:own-box", { position: { x: 600, y: 10 } });
  await app.waitFor("label:Which one?");
  await next(app);
  await app.waitFor("Not yet");
  await expect(app.press("label:own The locked one")).rejects.toMatchObject({ code: "ERR_NSH_TEST_DISABLED" });
  await app.press("label:own The red one");
  await app.waitFor("label:You took the red one.");
  await app.waitFor("own love 2 of 1280, Love 2");
  await app.waitFor("Narrator (over, 21)");
  await app.keyboard.press("shift+pageup");
  await app.waitFor("The red one, as before");
  expect(app.shows("The blue one, as before")).toBe(false);
  await app.waitFor("known, 1");
  await app.press("label:own The red one");
  await app.waitFor("label:You took the red one.");
  await next(app);
  await app.waitFor("Red Ending");
  await app.press("Title screen");
  await app.waitFor("You came back");
});

test("numbers choose from a list of the game's own", async () => {
  const app = await play({ parts: true });
  await app.press("label:own start");
  await app.waitFor("label:The first line, with red in it.");
  await next(app);
  await next(app);
  await app.waitFor("Not yet");
  await app.keyboard.press("2");
  await app.keyboard.press("3");
  await app.waitFor("label:You took the blue one.");
});

test("a menu of the game's own has the player's pages, and the means for its own", async () => {
  const app = await play({ parts: true });
  await app.press("label:own start");
  await app.waitFor("label:The first line, with red in it.");
  await next(app);
  await app.waitFor("label:Which one?");
  await app.press("label:own backlog");
  await app.waitFor("own menu: backlog, story");
  await app.waitFor("Rin: The first line, with red in it.");
  await app.waitFor("2 endings, 0 scenes");
  await app.press("label:own save into 1");
  await app.waitFor("slot 1: Which one?");
  await app.press("label:own mark on 1");
  await app.waitFor("Here (kept)");
  await app.press("label:own faster");
  await app.waitFor("speed 90");
  // The player's own content of the page.
  await app.press("label:own way");
  await app.waitFor("label:Go back to: The first line, with red in it.");
  await app.press("label:own page settings");
  await app.waitFor("own menu: settings, story");
  await app.waitFor("Text speed");
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("Text speed"));
  await app.press("label:own backlog");
  await app.waitFor("own menu: backlog, story");
  await app.press("label:back to The first line, with red in it.");
  await app.waitFor("label:The first line, with red in it.");
});

test("a part that fails gives way to the player's own", async () => {
  const app = await play({ broken: true });
  await app.waitFor("New game");
  await app.waitFor("text:/own stands in: out of order/");
  await app.press("New game");
  await app.waitFor("label:The first line, with red in it.");
  await next(app);
  await next(app);
  await app.press("label:The red one");
  await app.waitFor("label:You took the red one.");
  await app.press("label:Save");
  await app.waitFor("Slot 1");
});
