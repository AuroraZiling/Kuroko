import { expect, test } from "nsh/test";

import { leftOut, nextStep, weights } from "../src/look/exports";

const kind = (kind: string, bytes: number, before = bytes) => ({ kind, files: 1, bytes, before });

test("an export says what it weighs, the most first", () => {
  const assets = [kind("bg", 2e6, 5e6), kind("sprite", 1e6), kind("bgm", 4e6), kind("se", 1000, 1010), kind("font", 500)];
  const report = { ok: true, out: "", entry: "", files: 5, bytes: 9e6 + 1500, assets };
  expect(weights(report)).toEqual([
    { title: "Music and sounds", size: "4.0 MB", before: null },
    { title: "Pictures and models", size: "3.0 MB", before: "6.0 MB" },
    { title: "The player", size: "2.0 MB", before: null },
    { title: "Other files", size: "1 kB", before: null },
  ]);
});

test("an export says what it left out", () => {
  const report = { ok: true, out: "", entry: "", files: 0, bytes: 0 };
  expect(leftOut(report)).toBe(null);
  const files = ["a", "b", "c", "d", "e"].map((name) => `assets/bg/${name}.png`);
  expect(leftOut({ ...report, left_out: files.slice(0, 1) })).toBe("Left out, because no scene uses it: a.png");
  expect(leftOut({ ...report, left_out: files })).toBe("Left out, because no scene uses them: a.png, b.png, c.png and 2 more");
});

test("an export says how players get it, whatever system it is for", () => {
  const next = (target: string, here: string) => nextStep(target, { entry: "Game" }, here);
  expect(next("web", "windows")).toContain("online");
  expect(next("windows", "windows")).toBe("Zip the folder and hand it on. Players start “Game” in it.");
  expect(next("linux", "linux")).toBe(next("windows", "windows"));
  expect(next("linux", "windows")).toContain("on Linux");
  expect(next("macos", "windows")).toContain("Sign “Game” on a Mac");
});
