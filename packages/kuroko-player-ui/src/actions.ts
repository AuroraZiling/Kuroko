// What the keys and the buttons of a controller do in the story.

import type { KeyAction } from "./keys";
import { type Player, QUICK_SLOT } from "./player";

export const DOES: Readonly<Record<KeyAction, (player: Player) => void>> = {
  advance: (player) => player.press(),
  back: (player) => player.rollback(1),
  previousChoice: (player) => void player.previousChoice(),
  nextChoice: (player) => player.nextChoice(),
  skip: (player) => player.toggleSkip(),
  auto: (player) => player.toggleAuto(),
  hide: (player) => player.toggleHidden(),
  save: (player) => player.openPage("save"),
  load: (player) => player.openPage("load"),
  quickSave: (player) => void player.save(QUICK_SLOT),
  quickLoad: (player) => {
    if (player.saves().has(QUICK_SLOT)) player.askLoad(QUICK_SLOT);
  },
  backlog: (player) => player.openPage("backlog"),
  glossary: (player) => player.openGlossary(),
  map: (player) => player.openPage("map"),
  settings: (player) => player.openPage("settings"),
  voicing: (player) => void player.toggleVoicing(),
  describe: (player) => player.describe(),
};
