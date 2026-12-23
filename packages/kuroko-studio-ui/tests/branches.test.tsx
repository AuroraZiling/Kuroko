import { afterEach, beforeEach, expect, test } from "nsh/test";

import { type Opened, openStudio, picture } from "./game";

// Choices and conditions, by their forms.

const FILE = "scenes/ch01_post_office.scene.md";
const FIRST = "The post office on Lantern Hill closes today. Not for the night. For good.";
const BEFORE = "You have been here before, on an evening just like this one. The light has not moved.";
let studio: Opened;
beforeEach(async () => {
  studio = await openStudio({ reducedMotion: true });
  await studio.app.waitFor("label:Scene");
  await studio.app.waitFor("id:stage");
});
afterEach(() => studio.end());

/** The whole script as it is on disk, everything saved. */
async function saved() {
  await studio.app.keyboard.press("mod+s");
  await studio.app.wait(300);
  return studio.read(FILE);
}

test("a condition is changed part by part", async () => {
  const { app } = studio;
  await app.press("label:If persistent.evenings is more than 0");
  await app.waitFor("label:Compared");
  await app.press("label:Compared");
  await app.waitFor("is at least");
  await app.press("is at least");
  expect(await saved()).toContain(`@if persistent.evenings >= 0\n${BEFORE}\n@endif`);
  await app.press("Add another");
  await app.waitUntil(() => app.count("label:Compared") + app.count("label:It is") === 2);
  await app.press("label:How they go together");
  await app.press("or");
  await picture(app, "condition");
  expect(await saved()).toMatch(/@if persistent\.evenings >= 0 \|\| \S+ >= 1\n/);
  await app.press("label:Take this away >> nth=1");
  expect(await saved()).toContain(`@if persistent.evenings >= 0\n${BEFORE}`);
});

test("a condition has another way, and goes without its lines", async () => {
  const { app } = studio;
  const before = await studio.read(FILE);
  await app.press("label:If persistent.evenings is more than 0");
  await app.press("Otherwise");
  expect(await saved()).toContain(`${BEFORE}\n@else\n@endif`);
  // There is only one.
  expect(app.count("label:Otherwise")).toBe(1);
  await app.press("Always show these lines");
  const after = await saved();
  expect(after).not.toMatch(/@if|@else|@endif/);
  expect(after).toContain(BEFORE);
  await app.press(`text:${BEFORE}`);
  await app.keyboard.press("mod+z");
  await app.keyboard.press("mod+z");
  // A line that comes back into a condition is indented as the format has it.
  const plain = (source: string) => source.replaceAll(/^ +/gm, "");
  expect(plain(await saved())).toBe(plain(before));
});

test("a line is put into a condition", async () => {
  const { app } = studio;
  await app.hover(`text:${FIRST}`);
  await app.press("label:Block");
  await app.press("Only if…");
  await app.waitFor("The lines below, only if");
  await picture(app, "only-if");
  expect(await saved()).toMatch(new RegExp(`@if \\S[^\\n]*\\n+\\s*${FIRST.replaceAll(".", "\\.")}\\n+@endif`));
});

test("an option leads to a new part", async () => {
  const { app } = studio;
  await app.press("text:Read it together");
  await app.waitFor("Option: Read it together");
  await app.press("label:Leads to");
  await app.press("A new part");
  await app.wait(300);
  await picture(app, "new-part");
  const after = await saved();
  expect(after).toContain("- Read it together -> @set affection.rin += 2; @set read_letter = true; @jump #read_it_together");
  expect(after.trimEnd().endsWith("## read_it_together | Read it together")).toBe(true);
  expect(app.shows("label:/^What the option does: leads to Read it together/")).toBe(true);
});

test("an option has a condition, and what it changes", async () => {
  const { app } = studio;
  await app.press("text:Leave it sealed, and put it in the last mailbag");
  await app.waitFor("Option: Leave it sealed, and put it in the last mailbag");
  await app.press("Add a condition >> nth=0");
  await app.wait(300);
  // The form stays with its option.
  expect(app.shows("Option: Leave it sealed, and put it in the last mailbag")).toBe(true);
  expect(await saved()).toMatch(/- Leave it sealed, and put it in the last mailbag \[if: [^\]]+\] -> @set affection\.rin \+= 1; @jump #sealed/);
  await app.press("label:Remove set");
  expect(await saved()).toMatch(/last mailbag \[if: [^\]]+\] -> @jump #sealed/);
});

test("options are added and taken away", async () => {
  const { app } = studio;
  await app.press("text:Read it together");
  await app.press("label:Add an option");
  await app.type("label:Scene", "Burn it");
  expect(await saved()).toMatch(/@jump #sealed\n- Burn it ->/);
  await app.waitFor("Option: Burn it");
  await app.press("label:Remove this option");
  expect(await saved()).not.toContain("Burn it");
});

test("a condition that no parts can say is written as text", async () => {
  const { app } = studio;
  await app.press("label:If persistent.evenings is more than 0 >> nth=0");
  await app.press("As text");
  await app.clear("label:When");
  await app.type("label:When", "affection.rin * 2 > affection.haru");
  await app.submit("label:When");
  expect(await saved()).toContain(`@if affection.rin * 2 > affection.haru\n${BEFORE}`);
  // It cannot be taken apart, so it stays as it is.
  expect(app.shows("label:Compared")).toBe(false);
});
