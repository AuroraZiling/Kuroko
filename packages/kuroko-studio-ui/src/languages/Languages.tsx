import { cleanup, type JSX, Text, untracked, View } from "nsh";
import { follow } from "kuroko-player-ui";

import type { Rehearsal } from "../stage/rehearsal";
import type { GameLanguage } from "../native/types";
import type { Studio } from "../studio";
import { Empty } from "../ui";
import { t } from "../words";
import { languagesOf } from "./tongues";
import { Numbers } from "./Numbers";
import { Texts } from "./Texts";
import { Voices } from "./Voices";

/** What the list beside it has open. The stage speaks that language meanwhile. */
export function Languages(props: { studio: Studio; rehearsal: Rehearsal }): JSX.Element {
  const { studio, rehearsal } = props;
  const { tongue } = studio;
  const language = () => languagesOf(studio).find(({ tag }) => tag === tongue().tag) ?? null;
  // A language that is gone has no page.
  const part = () => (language() === null ? "numbers" : tongue().part);
  const told = () => {
    const now = language();
    return studio.view() !== "bible" || studio.section() !== "languages" || part() === "numbers" || now === null || now.own ? null : now.tag;
  };
  rehearsal.tell(untracked(told));
  follow(told, (tag) => rehearsal.tell(tag));
  cleanup(() => rehearsal.tell(null));
  const damaged = () => language()?.damaged === true;
  const page = () => (part() === "numbers" ? "numbers" : damaged() ? `damaged ${tongue().tag}` : `${part()} ${tongue().tag}`);
  return (
    <View class="flex-1">
      <Each of={[page()]} key={(page) => page}>
        {() => {
          const now = language();
          if (now === null || part() === "numbers") return <Numbers studio={studio} />;
          if (now.damaged) return <Damaged studio={studio} language={now} />;
          return part() === "texts" ? <Texts studio={studio} language={now} /> : <Voices studio={studio} language={now} />;
        }}
      </Each>
    </View>
  );
}

/** In place of a language whose file cannot be read. Nothing can be typed here: it would be written over what is there. */
function Damaged(props: { studio: Studio; language: GameLanguage }): JSX.Element {
  const file = `locales/${props.language.tag}.json`;
  const problem = () => props.studio.snapshot().problems.find((problem) => problem.file === file && problem.severity === "error");
  return (
    <Empty
      icon="warning"
      title={t("%{file} cannot be read", { file })}
      hint={t("What is translated in it is safe, and stays as it is. Mend it in a text editor, and it opens here at once.")}
    >
      <If when={problem()}>
        {(problem) => (
          <Text class="max-w-80 text-center text-note text-pretty text-faint">
            {t("Line %{line}: %{words}", { line: problem().range.start.line + 1, words: problem().message })}
          </Text>
        )}
      </If>
    </Empty>
  );
}
