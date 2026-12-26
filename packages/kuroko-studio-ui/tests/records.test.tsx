import { mkdir, unlink } from "fs/promises";
import { type App, afterEach, expect, test } from "nsh/test";

import { TABLES } from "../src/words";
import { openBand, openBible, type Opened, picture, said, until } from "./game";

let studio: Opened;
afterEach(async () => {
  const { app } = studio;
  // What was looked for has the index of the words open, which goes as the game is closed.
  if (app.shows("The Midnight Band") && app.shows("role:tab")) await close(app);
  await studio.end();
});

async function close(app: App): Promise<void> {
  await app.press("The Midnight Band >> nth=0");
  const words = ["Close the game", TABLES["zh-CN"]["Close the game"]!, TABLES.ja["Close the game"]!];
  await app.press(words.find((words) => app.shows(words))!);
  await app.waitUntil(() => !app.shows("role:tab"));
}

const FILE = "scenes/night1.scene.md";
const CALL = "@call ui:Tuner(night=1) -> heard";
const QUIET = { reducedMotion: true } as const;
const KEPT = { hinted: ["back"] };

async function saved(file: string): Promise<string> {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  // What is written anew inside of a condition is set in from its lines.
  return (await studio.read(file)).replaceAll(/^ +(?=@)/gm, "");
}
/** Takes back what was done last, from the script: a field that has the keyboard has steps of its own. */
async function back(app: App): Promise<void> {
  await app.keyboard.press("Escape");
  await app.wait(300);
  await app.keyboard.press("mod+z");
}
/** Writes a value into a field, and leaves it. */
async function fill(app: App, label: string, text: string, inside = ""): Promise<void> {
  await app.clear(`${inside}label:${label}`);
  await app.type(`${inside}label:${label}`, text);
  await app.submit(`${inside}label:${label}`);
}
const ASKED = "role:dialog >> ";
const choose = async (app: App, label: string, option: string) => {
  await app.press(`label:${label}`);
  await app.press(`role:option >> ${option}`);
};
/** Goes to the call at the beginning of the scene. */
async function atTheCall(app: App, shows = "Where each answer leads"): Promise<void> {
  // The scene is there as `callFirst` left it.
  await app.waitFor("Later.");
  await app.press("label:/^Call: Tuner/");
  await app.waitFor(`label:${shows}`);
}
/** Has the scene begin with the call, so that it is in view. */
async function callFirst(call = CALL): Promise<string> {
  const text = await studio.read(FILE);
  const at = text.indexOf(CALL);
  const block = text.slice(at, text.indexOf("@endif", at) + "@endif".length);
  const next = text.replace(block, "Later.").replace(/## start[^\n]*\n/, (head) => `${head}\n${block.replace(CALL, call)}\n\n`);
  await studio.write(FILE, next);
  return next;
}

test("a fourth station is added, told in another language and answered, without its code", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  const code = await studio.read("ui/Tuner.tsx");
  await callFirst();
  await openBible(app, "Stations");
  await app.waitFor("label:/^The ship channel/");
  await picture(app, "records");

  await app.press("label:Add to Stations");
  await app.type("role:dialog >> label:Name", "Harbor pilot");
  await app.waitUntil(() => app.value("role:dialog >> label:Id") === "harbor_pilot");
  await fill(app, "Id", "pilot", ASKED);
  await fill(app, "Place on the dial", "620", ASKED);
  await fill(app, "Reach", "60", ASKED);
  await app.type("role:dialog >> label:Heard on the first night", "A pilot, asking for a light");
  await picture(app, "record-add");
  await app.press("role:dialog >> role:button >> Add");
  await until(app, () => app.shows("label:/^Harbor pilot/") && !app.shows("role:dialog"));
  const file = "data/stations/pilot.yaml";
  const made = await studio.read(file);
  for (const line of ["id: pilot", "at: 620", "width: 60", 'name: "Harbor pilot"', 'night_1: "A pilot, asking for a light"']) expect(made).toContain(line);

  // In Chinese, beside what it says.
  await fill(app, "Heard on the first night in 简体中文", "领航员在要一盏灯");
  await until(app, async () => (await studio.read("locales/zh-CN.json")).includes("领航员在要一盏灯"));
  expect(await studio.read("locales/zh-CN.json")).toContain('"stations/pilot/night_1"');
  await picture(app, "record-page");

  // Another title is still the same record.
  await fill(app, "Name", "The pilot boat");
  await until(app, async () => /name: "?The pilot boat"?\n/.test(await studio.read(file)));
  await app.press("label:What to do with The pilot boat");
  await app.press("Move up");
  await until(app, async () => /order: 3/.test(await studio.read(file)));
  expect(await studio.read(file)).toContain("id: pilot");

  // The answer is declared with what happens then, as one change.
  await app.press("Write");
  await atTheCall(app);
  const extensions = await studio.read("ui/extensions.json");
  const script = await studio.read(FILE);
  await app.press("Add an answer…");
  await choose(app, "Answer", "The pilot boat");
  await picture(app, "branch-add");
  await app.press("role:dialog >> role:button >> Add");
  await until(app, async () => (await saved(FILE)).includes('@elif heard == "pilot"\n@jump #the_pilot_boat\n@else'));
  expect((await studio.read(FILE)).trimEnd()).toMatch(/## the_pilot_boat[^\n]*$/);
  expect(JSON.parse(await studio.read("ui/extensions.json")).calls["ui:Tuner"].other_mock_returns).toEqual(["ship", "music", "static", "pilot"]);
  await picture(app, "branches");
  await back(app);
  await until(app, async () => (await saved(FILE)) === script && (await studio.read("ui/extensions.json")) === extensions);
  await app.keyboard.press("mod+shift+z");
  await until(app, async () => (await saved(FILE)).includes('heard == "pilot"'));

  await studio.write(FILE, `${(await studio.read(FILE)).trimEnd()}\n\nThe pilot thanks you for the light.\n\n@jump #end\n`);
  await until(app, () => app.shows("The pilot thanks you for the light."));
  await app.press("label:/^Simulate .*pilot/i");
  await until(app, () => said(app).includes("The pilot thanks you"));
  // Between the stations it is noise, as ever.
  await app.press("label:/^Simulate static/");
  await until(app, () => said(app).includes("You turn the dial from one end to the other"));
  expect(await studio.read("ui/Tuner.tsx")).toBe(code);

  // And it is all there when the game is opened again.
  await close(app);
  await app.press("label:/^Open ?The Midnight Band$/");
  await app.waitFor("label:Find anything");
  await openBible(app, "Stations");
  await app.press("label:/^The pilot boat/");
  await app.waitFor("pilot · data/stations/pilot.yaml");
  expect(app.value("label:Heard on the first night in 简体中文")).toBe("领航员在要一盏灯");
});

test("what is not possible is not written", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  await openBible(app, "Stations");
  await app.press("label:Add to Stations");
  await app.type("role:dialog >> label:Name", "Another ship");
  await fill(app, "Id", "ship", ASKED);
  expect(app.shows("There is one of this name already.")).toBe(true);
  const ship = await studio.read("data/stations/ship.yaml");
  await app.press("role:dialog >> role:button >> Cancel");
  // Two files with one id: both are told of, and none is lost.
  await studio.write("data/stations/other.yaml", ship);
  await until(app, () => app.shows("label:/problem/"));
  expect(await studio.read("data/stations/ship.yaml")).toBe(ship);
  await studio.write("data/stations/other.yaml", "id: [");
  await until(app, () => app.shows("data/stations/other.yaml cannot be read. It is left as it is."));
  expect(await studio.read("data/stations/other.yaml")).toBe("id: [");
  // One that the story asks for goes only when that is known.
  await app.press("label:/^The ship channel/");
  await app.press("label:What to do with The ship channel");
  await app.press("Remove…");
  await app.waitFor("Remove The ship channel?");
  expect(app.shows("text:/The First Night.*line \\d+/")).toBe(true);
  await app.press("role:button >> Cancel");
  expect(await studio.read("data/stations/ship.yaml")).toBe(ship);
});

test("an answer leads somewhere else, and a change by hand shows in the card", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  const text = await callFirst();
  await atTheCall(app);
  await choose(app, "Where The orchestra leads", "numbers");
  const moved = text.replace('@if heard == "music"\n@jump #music', '@if heard == "music"\n@jump #numbers');
  await until(app, async () => (await saved(FILE)) === moved);
  // Another answer, by hand, with a line of its own: only that row is another one.
  const byHand = moved.replace('@elif heard == "ship"\n@jump #ship', '@elif heard == "ship" && pages > 2\nYou know that voice.\n\n@jump #ship');
  await studio.write(FILE, byHand);
  await until(app, () => app.shows("after 1 line of its own"));
  expect(app.shows("label:Answer 1") && app.shows("label:Answer 2")).toBe(true);
  expect(app.shows("label:Answer 3")).toBe(false);
  await picture(app, "branches-by-hand");
  // The first one goes; the next begins the condition, and nothing else is touched.
  await app.press("label:Remove what happens with The orchestra");
  const less = byHand.replace('@if heard == "music"\n@jump #numbers\n@elif', "@if");
  await until(app, async () => (await saved(FILE)) === less);
  await back(app);
  await until(app, async () => (await saved(FILE)) === byHand);
});

test("the answers of a screen are a list to be edited", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  await callFirst();
  await atTheCall(app);
  await app.press("Edit answers…");
  await app.waitFor("What ui:Tuner can answer");
  await app.press("Another answer");
  await app.type("role:dialog >> label:Answer 5", "ship");
  await app.waitFor("It is there already.");
  await app.clear("role:dialog >> label:Answer 5");
  await app.type("role:dialog >> label:Answer 5", "storm");
  await app.press("label:Make answer 5 the usual one");
  await picture(app, "answers");
  await app.press("role:dialog >> role:button >> Save");
  await until(app, async () => JSON.parse(await studio.read("ui/extensions.json")).calls["ui:Tuner"].mock_return === "storm");
  const { other_mock_returns } = JSON.parse(await studio.read("ui/extensions.json")).calls["ui:Tuner"];
  expect(other_mock_returns).toEqual(["numbers", "ship", "music", "static"]);
});

test("what comes back is kept in a variable that is made with it", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  const text = await callFirst("@call ui:Tuner(night=1)");
  await atTheCall(app, "Simulate result");
  const manifest = await studio.read("kuroko.json");
  await app.press("label:New variable for the result");
  await app.waitFor("role:dialog >> label:Name");
  await app.type("role:dialog >> label:Name", "station");
  await picture(app, "variable-for-result");
  await app.press("role:dialog >> role:button >> Create");
  await until(app, async () => (await saved(FILE)) === text.replace("@call ui:Tuner(night=1)\n", "@call ui:Tuner(night=1) -> station\n"));
  expect(JSON.parse(await studio.read("kuroko.json")).variables.station).toEqual({ type: "string", default: "" });
  await app.waitFor("The story goes on below, whatever comes back.");
  await back(app);
  await until(app, async () => (await saved(FILE)) === text && (await studio.read("kuroko.json")) === manifest);
});

const CARD = {
  id: "ui:Postcard",
  kind: "ui",
  name: "Postcard",
  module: "./Postcard.tsx",
  collections: {
    postcards: {
      name: "Postcards",
      display: { title: "title", thumbnail: "image" },
      fields: {
        title: { type: "string", localized: true, editor: { label: "Title" } },
        image: { type: "asset", kind: "bg", editor: { label: "Picture" } },
        back: { type: "string", localized: true, multiline: true, optional: true, editor: { label: "On the back" } },
      },
    },
  },
  args_schema: {
    card: { type: "ref", collection: "postcards", editor: { label: "Which card" } },
    more: { type: "list", items: { type: "ref", collection: "postcards" }, optional: true, editor: { label: "Under it" } },
  },
};
const PIER = "# From the drawer.\nid: pier\norder: 1\ntitle: The pier\nimage: control_room\n";
const HILL = "id: hill\norder: 2\ntitle: The hill\nimage: shore_dawn\n";

/** Gives the game a screen that shows a postcard, and shows one card twice at the beginning. */
async function withPostcards(): Promise<string> {
  await mkdir(`${studio.folder}/ui/Postcard`, { recursive: true });
  await mkdir(`${studio.folder}/data/postcards`, { recursive: true });
  await studio.write("ui/Postcard/Postcard.tsx", "export default function Postcard() {\n  return null;\n}\n");
  await studio.write("ui/Postcard/component.json", JSON.stringify(CARD, null, 2));
  await studio.write("data/postcards/pier.yaml", PIER);
  await studio.write("data/postcards/hill.yaml", HILL);
  const { calls } = JSON.parse(await studio.read("ui/extensions.json"));
  await studio.write("ui/extensions.json", JSON.stringify({ calls, components: ["./Postcard/component.json"] }, null, 2));
  const card = '@call ui:Postcard(card="pier")';
  const text = (await studio.read(FILE)).replace(/## start[^\n]*\n/, (head) => `${head}\n${card}\n\nOne.\n\n${card}\n\nTwo.\n\n`);
  await studio.write(FILE, text);
  return text;
}

test("a shared record changes for every place, and one place can have another", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  const text = await withPostcards();
  await app.waitFor("One.");
  await app.waitFor("label:/^Call: Postcard/ >> nth=1");
  await app.press("label:/^Call: Postcard/ >> nth=1");
  await app.waitFor("label:Which card");
  await app.waitFor("Shared by 2 places.");
  await picture(app, "record-select");

  // Here alone.
  await choose(app, "Which card", "The hill");
  const second = text.replace(/(ui:Postcard[\s\S]*)card="pier"/, '$1card="hill"');
  await until(app, async () => (await saved(FILE)) === second);
  await back(app);
  await until(app, async () => (await saved(FILE)) === text);

  // For both: the record is changed, no script is.
  await app.press("label:Edit The pier for every place");
  await app.waitFor("pier · data/postcards/pier.yaml");
  await choose(app, "Picture", "shore_dawn");
  await until(app, async () => (await studio.read("data/postcards/pier.yaml")) === PIER.replace("control_room", "shore_dawn"));
  expect(await studio.read(FILE)).toBe(text);
  await picture(app, "record-shared");

  // From the Bible into the card that the caret was in.
  await app.press("label:/^The hill/");
  await app.waitFor("hill · data/postcards/hill.yaml");
  await app.press("role:button >> Use here");
  await until(app, async () => (await saved(FILE)) === second);

  // A new one, made where it is needed.
  await app.waitFor("label:Which card");
  await app.press("label:Make a new one for Which card");
  await app.type("role:dialog >> label:Title", "The harbor");
  await app.press("role:dialog >> role:button >> Add");
  await until(app, async () => (await saved(FILE)).includes('card="the_harbor"'));
  expect(await studio.read("data/postcards/the_harbor.yaml")).toContain('title: "The harbor"');
});

test("a picture that is missing is not a record that is missing, and an old list writes nothing", async () => {
  studio = await openBand(QUIET, KEPT);
  const { app } = studio;
  await app.waitFor("label:Scene");
  const text = await withPostcards();
  await studio.write("data/postcards/pier.yaml", PIER.replace("control_room", "not_painted"));
  await app.waitFor("label:/^Call: Postcard/ >> nth=0");
  await app.press("label:/^Call: Postcard/ >> nth=0");
  await app.waitFor("Shared by 2 places.");
  expect(app.shows("text:/^There is no/")).toBe(false);
  // Several, in their order.
  await app.press("label:Under it >> Add one");
  await app.press("label:Under it >> Add one");
  await choose(app, "Under it 2", "The hill");
  await app.press("label:Move Under it 2 up");
  await until(app, async () => (await saved(FILE)) === text.replace('card="pier"', 'card="pier", more=["hill", "pier"]'));
  await app.press("label:Take Under it 2 out");
  await app.press("label:Take Under it 1 out");
  await until(app, async () => (await saved(FILE)) === text);
  // It goes while the list is open.
  await app.press("label:Which card");
  await app.waitFor("role:option >> The hill");
  await unlink(`${studio.folder}/data/postcards/hill.yaml`);
  if (app.shows("role:option >> The hill")) await app.press("role:option >> The hill");
  await until(app, () => !app.shows("role:option >> The hill"));
  expect(await saved(FILE)).toBe(text);
  // The record itself is gone: that is a mistake, and said at the card.
  await unlink(`${studio.folder}/data/postcards/pier.yaml`);
  await until(app, () => app.shows("There is no pier in Postcards."));
  expect(await studio.read(FILE)).toBe(text);
});

test("records in a small window, in the dark and in other languages", async () => {
  for (const language of ["zh-CN", "ja"] as const) {
    const t = (words: string) => TABLES[language][words]!;
    studio = await openBand({ ...QUIET, width: 1024, height: 640, colorScheme: "dark" }, { ...KEPT, language });
    const { app } = studio;
    await callFirst();
    await app.press(t("Bible"));
    await app.press("Stations");
    await app.press("label:/^The ship channel/");
    await picture(app, `records-${language}`);
    await app.press(t("Write"));
    await app.press("label:/Tuner/ >> nth=0");
    await app.waitFor(`label:${t("Where each answer leads")}`);
    await picture(app, `branches-${language}`);
    if (language === "zh-CN") {
      await close(app);
      await studio.end();
    }
  }
});
