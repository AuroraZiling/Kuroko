// What is read aloud of the story and its pages, as they change. The controls say who they are themselves.

import { computed, untracked } from "nsh";
import { t } from "nsh/i18n";

import { follow } from "../follow";
import type { Player } from "../player";
import type { PageName } from "../runtime/game-ui";
import { type Beat, type OptionView, type Speaker, spritesOf, type Voice } from "../runtime/protocol";
import { display } from "../story/value";
import { plain } from "../text";

/** Whether the voice of a line can be heard: then it is not read. */
function heard(player: Player, voice: Voice | null): boolean {
  if (!voice?.path) return false;
  const { master_volume, voice_volume, voices } = player.preferences();
  const own = voices[voice.character ?? ""];
  return master_volume > 0 && voice_volume > 0 && !own?.muted && (own?.volume ?? 1) > 0;
}

const option = ({ runs, enabled, hint }: OptionView, at: number, all: number): string => {
  const more = [plain(runs), enabled ? "" : t("voicing.locked"), hint ?? ""].filter(Boolean).join(", ");
  return t("voicing.option", { number: at + 1, all, text: more });
};

/** What is on the stage, in the words the scripts have for it. */
export function describe(player: Player): string {
  const stage = player.stage()?.snapshot;
  const picture = stage?.backdrop?.description;
  const present = stage === undefined ? [] : spritesOf(stage).map(({ name, placeholder }) => [name, placeholder].filter(Boolean).join(": "));
  const values = (player.view()?.hud ?? []).map(({ label, value }) => `${label}: ${display(value)}`);
  const all = [
    picture ? t("voicing.picture", { text: picture }) : "",
    present.length > 0 ? t("voicing.present", { names: present.join("; ") }) : "",
    ...values,
  ].filter(Boolean);
  return all.length === 0 ? t("voicing.nothing") : all.join(". ");
}

/** Has the player's voice read what comes, for as long as the component around it lives. */
export function narrate(player: Player): void {
  const { voicing } = player;
  /** Who spoke last: a name is read as somebody else speaks. */
  let speaker: string | null = null;
  let told: { beat: Beat; texts: string[] } | null = null;
  const line = (by: Speaker | null, words: string): string => {
    const name = by?.name ?? null;
    const other = name !== null && name !== speaker;
    speaker = name;
    return other ? `${name}: ${words}` : words;
  };
  let said = "";
  const read = (beat: Beat): string[] => {
    if (beat.type === "line") {
      said = plain(beat.runs);
      const words = line(beat.speaker, said);
      return heard(player, beat.voice) ? [] : [words];
    }
    if (beat.type === "choice") {
      const { prompt, options } = beat;
      // The line before asked the same.
      const asks = prompt !== null && plain(prompt.runs) !== said ? [line(prompt.speaker, plain(prompt.runs))] : [];
      return [...asks, ...options.map((each, at) => option(each, at, options.length))];
    }
    if (beat.type === "ended") return [beat.ending === null ? t("story.end") : t("story.ending"), beat.title ?? ""];
    return [];
  };
  const textsOf = (beat: Beat): string[] => {
    // It is read again as it was, such as when a page over it closes.
    if (told?.beat !== beat) told = { beat, texts: read(beat) };
    return told.texts;
  };
  const forget = () => {
    [speaker, told, said] = [null, null, ""];
  };
  /** The story, unless something is over it or it rushes by. */
  const shown = computed(() =>
    player.screen() === "story" && !player.staging() && !player.skipping() && !player.covered() ? player.view() : null,
  );
  const pageName = (page: PageName) => t(`page.${page}`);

  // The question first: what its answer leads to is read after it.
  follow(player.question, (question) => {
    if (question === null) voicing.stop();
    else voicing.tell([question.title, question.message]);
  });
  follow(shown, (view) => {
    const texts = view === null ? [] : textsOf(view.beat);
    if (texts.length > 0) voicing.tell(texts, player.game().language);
    else if (!player.covered()) voicing.stop();
  });
  follow(player.screen, (screen) => {
    if (screen !== "title") return;
    forget();
    voicing.tell([player.game().title]);
  });
  follow(player.page, (page) => page !== null && voicing.tell([pageName(page)]));
  follow(player.lookup, (lookup) => {
    if (lookup === null) return;
    const { title, paragraphs } = player.entry(lookup.key);
    voicing.tell([title, ...paragraphs.map(plain)], player.game().language);
  });
  follow(player.notice, (notice) => notice !== null && voicing.add(notice.text));

  /** Says where the player is, to who only begins to listen. */
  const welcome = () => {
    const page = player.page();
    const view = shown();
    if (page !== null) voicing.add(pageName(page));
    else if (view === null) voicing.add(player.game().title);
    else for (const text of textsOf(view.beat)) voicing.add(text, player.game().language);
  };
  follow(voicing.on, (on) => {
    if (!on) return;
    forget();
    voicing.tell([t("voicing.on")]);
    welcome();
  });
  untracked(welcome);
}
