import { cleanup, type JSX, signal, Text, untracked, View } from "nsh";
import { follow } from "kuroko-player-ui";

import type { GameLanguage } from "../native/types";
import type { Rehearsal } from "../stage/rehearsal";
import type { Studio } from "../studio";
import { Empty } from "../ui";
import { t } from "../words";
import { Crumbs } from "./Crumbs";
import { Numbers } from "./Numbers";
import type { Reviewing } from "./reviewing";
import { Texts } from "./Texts";
import { reviewed } from "./tongues";
import { Voices } from "./Voices";

export interface LanguagesProps {
  studio: Studio;
  rehearsal: Rehearsal;
  reviewing: Reviewing;
}

/** All languages with how far they are, or the list of what is gone through in one. The stage speaks that one meanwhile. */
export function Languages(props: LanguagesProps): JSX.Element {
  const { studio, rehearsal, reviewing } = props;
  const { tongue, listener } = studio;
  const language = () => reviewing.language();
  const told = () => {
    const now = language();
    return reviewed(studio) === null || now === null || now.own ? null : now.tag;
  };
  rehearsal.tell(untracked(told));
  follow(told, (tag) => rehearsal.tell(tag));
  cleanup(() => rehearsal.tell(null));
  const width = signal(0);
  // A language that is gone has no page.
  const page = () => {
    const { part, tag } = tongue();
    const now = language();
    return now === null || part === "numbers" ? "numbers" : now.damaged ? `damaged ${tag}` : `${part} ${tag}`;
  };
  return (
    <View class="flex-1" onLayout={({ bounds }) => width.set(bounds.size.width)}>
      <Crumbs studio={studio} reviewing={reviewing} language={language()} width={width()} />
      <Each of={[page()]} key={(page) => page}>
        {() => {
          const now = untracked(language);
          const { part } = untracked(tongue);
          if (now === null || part === "numbers") return <Numbers studio={studio} />;
          if (now.damaged) return <Damaged studio={studio} language={now} waits={reviewing.texts.waits(now.tag)} />;
          cleanup(() => listener.stop());
          return part === "texts" ? (
            <Texts studio={studio} queue={reviewing.texts} name={now.name} width={width()} />
          ) : (
            <Voices studio={studio} queue={reviewing.voices} name={now.name} width={width()} />
          );
        }}
      </Each>
    </View>
  );
}

/** In place of a language whose file cannot be read. Nothing can be typed here: it would be written over what is there. */
function Damaged(props: { studio: Studio; language: GameLanguage; waits: boolean }): JSX.Element {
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
      <If when={props.waits}>
        <Text class="max-w-80 text-center text-note text-pretty text-muted-foreground">{t("What you typed last is not lost. It is in its field again once the file can be read.")}</Text>
      </If>
    </Empty>
  );
}
