import type { JSX } from "nsh";

import type { Studio } from "../studio";
import { Button, Empty } from "../ui";
import { t } from "../words";
import { Character } from "./Character";
import { Page } from "./Page";

/** The card of the character who is open. */
export function CastPage(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const open = () => studio.snapshot().characters.filter((character) => character.id === studio.person());
  return (
    <>
      <Each of={open()} key={(character) => character.id}>
        {(character) => <Character studio={studio} character={character} />}
      </Each>
      <If when={open().length === 0}>
        <Empty icon="person" title={t("Who is in the story?")} hint={t("A character has a name, a color, and the pictures of their expressions.")}>
          <Button variant="primary" icon="plus" onPress={() => studio.making.set("character")}>{t("New character")}</Button>
        </Empty>
      </If>
    </>
  );
}

/** The page of the notes that is open. */
export function NotesPage(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const open = () => [...studio.snapshot().lore, ...studio.snapshot().glossary].filter((page) => page.file === studio.page());
  return (
    <>
      <Each of={open()} key={(page) => page.file}>
        {(page) => <Page studio={studio} file={page().file} />}
      </Each>
      <If when={open().length === 0}>
        <Empty icon="book" title={t("Keep notes on the story")} hint={t("Places, rules, history: whatever has to stay the same. Players never see them.")}>
          <Button variant="primary" icon="plus" onPress={() => studio.making.set("page")}>{t("New page")}</Button>
        </Empty>
      </If>
    </>
  );
}
