import { type JSX, Text, View } from "nsh";

import type { Flowchart, FlowchartView, Replay, SceneInfo } from "../native/types";
import type { Studio } from "../studio";
import { Button, Choice, ChoiceTitle, Choose, Field, IconButton, type Option, Section, Select, Sheet, TextInput } from "../ui";
import { pair } from "../wording";
import { t, told, w } from "../words";
import { Gallery } from "./Gallery";

const VIEWS: { value: FlowchartView; title: string; about: string }[] = [
  { value: "off", title: w("No map"), about: w("The menu has no such page.") },
  { value: "visited", title: w("What was read"), about: w("Only the parts somebody has been to.") },
  { value: "full", title: w("The whole story"), about: w("What was not read yet is there, without its name.") },
];

/** What players can go back to: the map of the story in their menu, and what is in their gallery. */
export function Again(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const scenes = () => studio.snapshot().scenes;
  const places = (): Option[] =>
    scenes().flatMap((scene) =>
      scene.labels.map((label) => ({ value: `${scene.id}#${label.id}`, title: label.title ?? label.id, group: scene.title })),
    );
  return (
    <Sheet>
      <MapForm studio={studio} places={places()} />
      <Replays studio={studio} scenes={scenes()} places={places()} />
      <Gallery studio={studio} />
    </Sheet>
  );
}

function MapForm(props: { studio: Studio; places: readonly Option[] }): JSX.Element {
  const { studio } = props;
  const now = (): Flowchart => {
    const { flowchart = "off" } = studio.snapshot().manifest;
    return typeof flowchart === "string" ? { show: flowchart } : flowchart;
  };
  const hidden = () => now().hidden ?? [];
  const write = ({ show, hidden = [] }: Flowchart) => {
    const plain = show === "off" ? null : show;
    studio.setManifest(["flowchart"], hidden.length > 0 ? { show, hidden: [...hidden] } : plain);
  };
  const others = () => props.places.filter(({ value }) => !hidden().includes(value));
  const nameOf = (place: string) => props.places.find(({ value }) => value === place)?.title ?? place;
  return (
    <Section title={t("Story map")} hint={t("A page of the players' menu, with the parts of the story and the ways between them. From a part they can read on again.")}>
      <Choose label={t("What the map shows")} class="flex-row flex-wrap gap-2">
        <Each of={told(VIEWS)} key={({ value }) => value}>
          {(view) => (
            <Choice
              label={pair(view().title, view().about)}
              chosen={now().show === view().value}
              class="min-w-40 flex-1 gap-0.5 px-3 py-2.5"
              onChoose={() => write({ ...now(), show: view().value })}
            >
              <ChoiceTitle chosen={now().show === view().value} class="text-body">{view().title}</ChoiceTitle>
              <Text class="text-note text-faint">{view().about}</Text>
            </Choice>
          )}
        </Each>
      </Choose>
      <If when={now().show !== "off"}>
        <Field layout="row" label={t("Left out")} hint={t("A surprise, or a part that is only there for the script.")}>
          <View class="gap-1.5">
            <Each of={hidden()} key={(place) => place}>
              {(place) => (
                <View class="h-8 flex-row items-center gap-1.5">
                  <Text class="truncate min-w-0 flex-1 text-body text-foreground">{nameOf(place())}</Text>
                  <IconButton
                    size="sm"
                    icon="close"
                    label={t("Show %{place} again", { place: nameOf(place()) })}
                    onPress={() => write({ ...now(), hidden: hidden().filter((other) => other !== place()) })}
                  />
                </View>
              )}
            </Each>
            <Select
              label={t("Leave a part out")}
              searchable
              placeholder={t("Leave a part out…")}
              options={others()}
              value={null}
              onChange={(place) => place && write({ ...now(), hidden: [...hidden(), place] })}
            />
          </View>
        </Field>
      </If>
    </Section>
  );
}

function Replays(props: { studio: Studio; scenes: readonly SceneInfo[]; places: readonly Option[] }): JSX.Element {
  const { studio } = props;
  const replays = () => studio.snapshot().manifest.replays ?? [];
  const write = (next: readonly Replay[]) => studio.setManifest(["replays"], next.length > 0 ? next.map((replay) => ({ ...replay })) : null);
  const change = (at: number, to: Replay) => write(replays().map((replay, index) => (index === at ? to : replay)));
  const add = () => {
    const free = ({ value }: Option) => !replays().some((replay) => value === `${replay.scene}#${replay.first}`);
    const place = props.places.find(free) ?? props.places[0];
    if (place === undefined) return;
    const [scene = "", first = ""] = place.value.split("#");
    write([...replays(), { title: place.title, scene, first }]);
  };
  const titleOf = (place: string) => props.places.find(({ value }) => value === place)?.title;
  /** Another beginning is most often another scene, with another end, and another name unless it was given one. */
  const begin = (at: number, place: string) => {
    const [scene = "", first = ""] = place.split("#");
    const { last, ...rest } = replays()[at]!;
    const given = rest.title !== titleOf(`${rest.scene}#${rest.first}`);
    const title = given ? rest.title : (titleOf(place) ?? rest.title);
    change(at, { ...rest, title, scene, first, ...(last !== undefined && scene === rest.scene ? { last } : {}) });
  };
  const end = (at: number, label: string) => {
    const { last: _, ...rest } = replays()[at]!;
    change(at, label === rest.first ? rest : { ...rest, last: label });
  };
  const endings = (replay: Replay): Option[] =>
    (props.scenes.find(({ id }) => id === replay.scene)?.labels ?? []).map(({ id, title }) => ({ value: id, title: title ?? id }));
  return (
    <Section
      title={t("Scenes to play again")}
      hint={t("A page of the gallery. A scene is there once it was read to its end, and playing it again changes no save.")}
      actions={
        <Button size="sm" icon="plus" disabled={props.places.length === 0} onPress={add}>
          {t("Add a scene")}
        </Button>
      }
    >
      <View class="gap-3">
        <Each of={replays()} key="index">
          {(replay, index) => (
            <View class="gap-1.5 rounded-(--radius-card) border border-border bg-card p-3">
              <View class="flex-row items-center gap-1.5">
                <View class="flex-1">
                  <TextInput
                    label={t("Name of scene %{index}", { index: index() + 1 })}
                    value={replay().title}
                    onChange={(title) => title.trim() !== "" && change(index(), { ...replay(), title: title.trim() })}
                  />
                </View>
                <IconButton
                  size="sm"
                  icon="close"
                  label={t("Take %{title} away", { title: replay().title })}
                  onPress={() => write(replays().filter((_, other) => other !== index()))}
                />
              </View>
              <Field layout="row" label={t("From")}>
                <Select
                  label={t("Where scene %{index} begins", { index: index() + 1 })}
                  searchable
                  options={props.places}
                  value={`${replay().scene}#${replay().first}`}
                  onChange={(place) => place && begin(index(), place)}
                />
              </Field>
              <Field layout="row" label={t("To the end of")}>
                <Select
                  label={t("Where scene %{index} ends", { index: index() + 1 })}
                  options={endings(replay())}
                  value={replay().last ?? replay().first}
                  onChange={(label) => label && end(index(), label)}
                />
              </Field>
            </View>
          )}
        </Each>
      </View>
    </Section>
  );
}
