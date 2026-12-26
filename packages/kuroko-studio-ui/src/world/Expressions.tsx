import { type JSX, Text, View } from "nsh";
import { Button as Base, RadioGroup } from "nsh/base";

import { isPlayed, layersOf, spriteOf } from "../library/faces";
import { FileDrop } from "../library/Files";
import { spaced } from "../library/items";
import { Lift } from "../library/Lift";
import { Puttable } from "../library/Putting";
import { PictureOption } from "../stage/PictureOption";
import { Button, ContextMenu, Dialog, Field, Icon, RING, searching, TextInput, Unfound } from "../ui";
import { t } from "../words";
import type { Drawing } from "./drawing";

/** From how many expressions on they can be searched. */
const MANY = 12;

/** The faces of somebody, from near by. A press shows one large; pictures can be dropped on them, and beside them. */
export function Expressions(props: { drawing: Drawing }): JSX.Element {
  const { drawing } = props;
  const { studio, character, looking } = drawing;
  const all = () => Object.keys(character().expressions);
  const { query: wanted, ref, clear } = searching();
  const searched = () => all().length > MANY;
  const found = () => {
    const words = searched() ? wanted().trim().toLowerCase() : "";
    return words === "" ? all() : all().filter((key) => spaced(key).toLowerCase().includes(words) || key.toLowerCase().includes(words));
  };
  return (
    <View class="gap-3" testID="expressions">
      <If when={searched()}>
        <TextInput icon="search" label={t("Find an expression")} ref={ref} placeholder={t("Find")} value={wanted()} onInput={wanted.set} />
      </If>
      <FileDrop class="-m-2 rounded-(--radius-card) border border-dashed p-1.5" over="border-accent bg-chosen" idle="border-transparent" onFiles={drawing.add}>
        <RadioGroup accessibilityLabel={t("Expressions")} class="flex-row flex-wrap gap-1">
          <Each of={found()} key={(key) => key}>
            {(key) => (
              <Puttable studio={studio} item={drawing.item(key())} buttonClass="inset-x-2 top-18.5">
                <ContextMenu commands={drawing.commands(key())}>
                  <FileDrop class="rounded-(--radius-card)" over="bg-chosen" onFiles={(files) => drawing.take(key(), files)}>
                    <Lift enters studio={studio} item={drawing.item(key())}>
                      <PictureOption
                        shape="portrait"
                        character={character()}
                        name={key()}
                        layers={layersOf(studio, character(), key(), looking.dress())}
                        description={spriteOf(studio, character(), key(), looking.dress())?.description}
                        played={isPlayed(character())}
                        checked={looking.face() === key()}
                        onChoose={() => looking.see(key())}
                      />
                    </Lift>
                  </FileDrop>
                </ContextMenu>
              </Puttable>
            )}
          </Each>
          <Base
            accessibilityLabel={t("Add an expression")}
            onPress={drawing.ask}
            class={`m-1 h-24 w-24 items-center justify-center gap-2 rounded-(--radius-control) border border-dashed border-input transition-colors duration-120 hover:border-accent hover:bg-hover active:bg-press ${RING}`}
          >
            <Icon name="plus" class="tint-faint" />
            <Text class="text-center text-note text-muted-foreground">{t("Add one, or drop pictures")}</Text>
          </Base>
        </RadioGroup>
      </FileDrop>
      <If when={found().length === 0 && all().length > 0}>
        <Unfound title={t("No expression is called that.")} onClear={clear} />
      </If>
      <Question drawing={drawing} />
    </View>
  );
}

function Question(props: { drawing: Drawing }): JSX.Element {
  const { asked, words, named, confirm, character, looking } = props.drawing;
  const kind = () => asked()?.kind;
  const free = () => (kind() === "describe" ? words().trim() !== "" : named().trouble === null);
  return (
    <Dialog
      open={asked() !== null}
      title={kind() === "describe" ? t("What should it show?") : kind() === "rename" ? t("Another name") : t("New expression")}
      message={
        kind() === "describe"
          ? t("The stage shows these words until there is a picture.")
          : kind() === "rename"
            ? t("Its pictures get the name too. Scripts keep the old one, and the checks list where.")
            : undefined
      }
      action={kind() === "describe" ? t("Describe") : kind() === "rename" ? t("Rename") : t("Add")}
      disabled={!free()}
      onClose={() => asked.set(null)}
      onConfirm={confirm}
    >
      <If
        when={kind() === "describe"}
        else={
          <View class="gap-2">
            <Field label={t("Name")} hint={t("Scripts use it after the speaker, as in **Rin** (smile): …")}>
              <TextInput
                label={t("Name")}
                autoFocus
                value={words()}
                invalid={named().trouble === "none" || named().trouble === "taken"}
                placeholder={t("smile")}
                onInput={words.set}
              />
            </Field>
            {/* It keeps its height, so that the buttons stay where they are. */}
            <View class="h-7 flex-row items-center gap-2" accessibilityLiveRegion="polite">
              <Text class={`min-w-0 flex-1 truncate text-note ${named().trouble === "none" || named().trouble === "taken" ? "text-destructive" : "text-muted-foreground"}`}>
                {named().trouble === "empty"
                  ? ""
                  : named().trouble === "none"
                    ? t("It needs a name with letters or digits.")
                    : named().trouble === "taken"
                      ? t("%{who} has %{name} already.", { who: character().name, name: named().there! })
                      : t("Scripts call it %{name}.", { name: named().key })}
              </Text>
              <If when={named().trouble === "taken"}>
                <Button
                  size="sm"
                  onPress={() => {
                    looking.see(named().there!);
                    asked.set(null);
                  }}
                >
                  {t("Show it")}
                </Button>
              </If>
            </View>
          </View>
        }
      >
        <TextInput label={t("Description")} autoFocus rows={3} value={words()} onInput={words.set} />
      </If>
    </Dialog>
  );
}
