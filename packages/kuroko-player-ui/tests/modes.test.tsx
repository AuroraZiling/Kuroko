import { type App, expect, test } from "nsh/test";

import type { StageSnapshot } from "../src/runtime/protocol";
import { placeOfBubble, sideOf, spotOf, TAIL } from "../src/story/spot";
import { begin, next } from "./play";

const MORE = {
  "characters/mika.yaml": 'id: mika\nname: Mika\nbubble_anchor: [0.4, 0.2]\nexpressions:\n  normal:\n    placeholder: "A raincoat"\n',
  "characters/me.yaml": 'id: me\nname: Yuma\nexpressions:\n  normal:\n    placeholder: "Yuma"\n',
};

const STREET = `@show rin/normal at=left
@show mika/normal at=right
@mode bubble

**Rin**: You came.

@move rin at=far_right duration=1s

**Rin**: Let me see your hand.

The rain gets louder.

@hide mika

**Mika**: Is somebody there?
@choice
- Say nothing -> @jump #end
- Run -> @jump #end

## end
@mode adv
The end.
`;

/** The middle of what is shown there. */
const middle = (app: App, at: string) => {
  const { x, width } = app.layout(at)!;
  return x + width / 2;
};

test("a bubble stands beside who speaks, and what nobody there says at the foot", async () => {
  const app = await begin(STREET, { params: { more: MORE } });
  await app.waitFor("label:You came.");
  await app.clock!.runFor(3000);
  // The layout knows nothing of transforms: the last test says where a bubble goes.
  expect(app.shows("id:bubble") && !app.shows("id:told")).toBe(true);
  await next(app);
  await app.waitFor("label:Let me see your hand.");
  await app.clock!.runFor(3000);
  expect(app.shows("id:bubble")).toBe(true);
  await next(app);
  await app.waitFor("label:The rain gets louder.");
  await app.waitUntil(() => !app.shows("id:bubble"));
  expect(Math.abs(middle(app, "id:told") - 640) < 2).toBe(true);
  expect(app.layout("id:told")!.y > 500).toBe(true);
  await next(app);
  await app.waitFor("label:Is somebody there?");
  expect(app.shows("Mika")).toBe(true);
  await next(app);
  await app.waitFor("Say nothing");
  await app.clock!.runFor(1000);
  // The options stand over what they answer.
  const told = app.layout("id:told")!;
  const last = app.layout("label:Run")!;
  expect(last.y + last.height <= told.y).toBe(true);
  // The way back and a save keep the mode.
  await app.keyboard.press("pageup");
  await app.waitFor("id:told");
  await app.keyboard.press("f5");
  await app.clock!.runFor(500);
  await next(app);
  await app.press("label:Run");
  await app.waitFor("label:The end.");
  await app.waitUntil(() => !app.shows("id:told"));
  await app.press("label:Q.Load");
  await app.press("label:Load this save? >> Load");
  await app.waitFor("id:told");
});

const MESSAGES = `@mode chat as=me

Friday, 23:41

**Rin**: Are you home?

**Rin**: You forgot your umbrella.

**me**: Keep it.

**Mika**: This is a group chat.

@choice
- Oh no -> @jump #end
- I know -> @jump #end

## end
@mode adv
The end.
`;

test("messages stand on a phone, those of its owner at the right", async () => {
  const app = await begin(MESSAGES, { params: { more: MORE } });
  await app.waitFor("Friday, 23:41");
  await app.waitFor("Messages");
  for (const said of ["Are you home?", "You forgot your umbrella.", "Keep it.", "This is a group chat."]) {
    await next(app);
    await app.waitFor(`label:${said}`);
  }
  await app.waitFor("Rin, Mika");
  const phone = app.layout("id:chat")!;
  const [rin, own] = [app.layout("label:You forgot your umbrella.")!, app.layout("label:Keep it.")!];
  expect(rin.x - phone.x < 100).toBe(true);
  expect(phone.x + phone.width - own.x - own.width < 60).toBe(true);
  // A message comes whole: its first press goes on already.
  await app.press("id:player", { position: { x: 200, y: 200 } });
  await app.waitFor("Oh no");
  await app.clock!.runFor(1000);
  const option = app.layout("label:Oh no")!;
  expect(option.x > phone.x && option.y > own.y && option.y + option.height < phone.y + phone.height).toBe(true);
  await app.keyboard.press("f5");
  await app.press("Oh no");
  await app.waitFor("label:The end.");
  await app.waitUntil(() => !app.shows("id:chat"));
  await app.press("label:Q.Load");
  await app.press("label:Load this save? >> Load");
  await app.waitFor("Oh no");
  expect(app.shows("Friday, 23:41") && app.shows("label:Keep it.")).toBe(true);
});

test("a game brings its own bubble and its own phone", async () => {
  const app = await begin("@show rin/normal at=left\n@mode bubble\n\n**Rin**: You came.\n\nIt rains.\n\n@mode chat as=me\n\n**Rin**: Home?\n\n**me**: Yes.", {
    params: { more: MORE, parts: true },
    start: "label:own start",
  });
  await app.waitFor("label:You came.");
  await app.waitFor("own bubble of Rin, tail left");
  await next(app);
  await app.waitFor("own bubble of nobody, no tail");
  await next(app);
  await app.waitFor("own phone with Rin");
  await next(app);
  await app.waitFor("text:mine: Yes.");
  expect(app.shows("text:theirs: Home?")).toBe(true);
});

test("a bubble or a phone that fails gives way to the player's own", async () => {
  const app = await begin("@show rin/normal at=left\n@mode bubble\n\n**Rin**: You came.\n\n@mode chat as=me\n\n**Rin**: Home?", {
    params: { more: MORE, parts: true, broken: true },
  });
  await app.waitFor("label:You came.");
  await next(app);
  await app.waitFor("id:chat");
  await app.waitFor("label:Home?");
});

const STAGE = { x: 0, y: 0, width: 1280, height: 720 };
const AREA = { x: 20, y: 20, width: 1240, height: 640 };

test("where a bubble stands", () => {
  const snapshot = (camera: object, ...characters: object[]) =>
    ({
      camera: { zoom: 1, x: 0, y: 0, ...camera },
      characters: characters.map((given) => ({ x: 0.5, y: 1, anchor_x: 0.5, anchor_y: 1, scale: 1, flip: false, ...given })),
    }) as unknown as StageSnapshot;
  const near = (a: number, b: number) => Math.abs(a - b) < 0.01;
  // 0.9 of the stage high, standing on its foot.
  const plain = spotOf(snapshot({}, { id: "rin" }), "rin", [0.3, 0.1], 0.5, STAGE)!;
  expect(near(plain.x, 640 - 0.2 * 648 * 0.5) && near(plain.y, 720 - 0.9 * 648)).toBe(true);
  // Drawn the other way around, and seen from nearer.
  const flipped = spotOf(snapshot({}, { id: "rin", flip: true }), "rin", [0.3, 0.1], 0.5, STAGE)!;
  expect(near(flipped.x, 640 + 0.2 * 648 * 0.5)).toBe(true);
  const close = spotOf(snapshot({ zoom: 2, x: 0.1 }, { id: "rin" }), "rin", [0.5, 0.1], 0.5, STAGE)!;
  expect(near(close.x, 640 - 0.1 * 2 * 1280) && close.head === plain.head * 2).toBe(true);
  // A camera that leans to the right shows the head further to the left, and nearer for the corners to be filled.
  const leaning = spotOf(snapshot({ roll: 10 }, { id: "rin" }), "rin", [0.5, 0.1], 0.5, STAGE)!;
  const [near10, up] = [Math.cos(Math.PI / 18) + (Math.sin(Math.PI / 18) * 16) / 9, 0.9 * 648 - 360];
  expect(near(leaning.x, 640 - up * near10 * Math.sin(Math.PI / 18)) && near(leaning.y, 360 - up * near10 * Math.cos(Math.PI / 18))).toBe(true);
  expect(spotOf(snapshot({}), "rin", [0.5, 0.1], 0.5, STAGE)).toBe(null);

  const at = (x: number, y = 200) => ({ x, y, head: 60 });
  expect(sideOf(at(300), [], AREA).tail).toBe("left");
  expect(sideOf(at(1000), [], AREA).tail).toBe("right");
  // Somebody beside them is in the way.
  expect(sideOf(at(500), [at(760)], AREA).tail).toBe("right");
  expect(sideOf(at(640), [at(400), at(880)], AREA).tail).toBe("top");
  const size = { width: 400, height: 120 };
  const beside = placeOfBubble(at(300), "left", size, AREA);
  expect(beside).toEqual({ x: 300 + 60 + TAIL.length, y: 160, tail: 40 });
  // It stays in the window, whoever leaves it.
  for (const tail of ["left", "right", "top"] as const) {
    for (const spot of [at(-400, -300), at(1700, 900)]) {
      const { x, y, tail: along } = placeOfBubble(spot, tail, size, AREA);
      expect(x >= 20 && x + 400 <= 1260 && y >= 20 && y + 120 <= 660).toBe(true);
      expect(along > 0 && along < (tail === "top" ? 400 : 120)).toBe(true);
    }
  }
});
