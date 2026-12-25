import { type JSX, Text, View } from "nsh";
import { Button as Base } from "nsh/base";

import type { Amount, CountUnit, GameLanguage, Stats } from "../native/types";
import type { Studio } from "../studio";
import { Icon, RING, Section, Sheet } from "../ui";
import { phrases } from "../wording";
import { t, tn } from "../words";
import { done, languagesOf, share, whole } from "./tongues";

/** `5130 words`. */
const counted = (count: number, unit: CountUnit) =>
  unit === "words"
    ? tn(count, "%{number} word", "%{number} words", { number: whole(count) })
    : tn(count, "%{number} character", "%{number} characters", { number: whole(count) });

function time(minutes: number): string {
  const all = Math.ceil(minutes);
  const [hours, rest] = [Math.floor(all / 60), all % 60];
  return hours === 0 ? t("%{minutes} min", { minutes: all }) : t("%{hours} h %{minutes} min", { hours, minutes: rest });
}

const lines = (count: number) => tn(count, "%{number} line", "%{number} lines", { number: whole(count) });

/** Every language with how far it is, and how much there is to read: in all, in each scene, by each character. */
export function Numbers(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const stats = () => studio.ask<Stats>((project) => project.stats());
  const color = (id: string | null) => studio.snapshot().characters.find((character) => character.id === id)?.theme_color;
  const most = (all: readonly Amount[]) => Math.max(1, ...all.map(({ count }) => count));
  /** How much a player reads in it. */
  const amount = (tag: string) => {
    const told = stats().languages.find(({ language }) => language === tag);
    return told && `${lines(told.lines)} · ${counted(told.count, told.unit)}`;
  };
  return (
    <Sheet>
      <View class="gap-2">
        <Each of={languagesOf(studio)} key={({ tag }) => tag}>
          {(language) => <Language studio={studio} language={language()} amount={amount(language().tag)} />}
        </Each>
        <If when={languagesOf(studio).length === 1}>
          <Text class="px-1 pt-1 text-note text-pretty text-faint">{t("The game speaks one language. Add another to translate it.")}</Text>
        </If>
      </View>
      <Section title={t("The whole story")} hint={t("Every way through it counts, so it is more than one player reads at once.")}>
        <View class="flex-row flex-wrap gap-3">
          <Figure value={counted(stats().count, stats().unit)} what={t("about %{time} to read", { time: time(stats().minutes) })} />
          <Figure value={lines(stats().lines)} what={stats().to_voice === 0 ? t("none is to have a voice") : t("%{done} of %{all} voices recorded", { done: whole(stats().voiced), all: whole(stats().to_voice) })} />
          <Figure
            value={tn(stats().choices, "%{count} choice", "%{count} choices")}
            what={tn(stats().options, "with one option", "with %{count} options")}
          />
          <Figure value={tn(stats().endings, "%{count} ending", "%{count} endings")} what={tn(stats().scenes.length, "in one scene", "in %{count} scenes")} />
        </View>
      </Section>
      <Section title={t("Scenes")}>
        <View class="-mx-2.5">
          <Each of={stats().scenes} key={({ scene }) => scene}>
            {(scene) => (
              <Bar
                title={scene().title}
                detail={`${lines(scene().lines)} · ${time(scene().minutes)}`}
                value={counted(scene().count, stats().unit)}
                part={scene().count / most(stats().scenes)}
                onPress={() => studio.openScene(scene().file)}
              />
            )}
          </Each>
        </View>
      </Section>
      <Section title={t("Who says how much")}>
        <View class="-mx-2.5">
          <Each of={stats().speakers} key={({ speaker }) => speaker ?? ""}>
            {(speaker) => (
              <Bar
                title={speaker().name ?? t("Narrator")}
                detail={speaker().voiced > 0 ? `${lines(speaker().lines)} · ${tn(speaker().voiced, "%{count} voice", "%{count} voices")}` : lines(speaker().lines)}
                value={counted(speaker().count, stats().unit)}
                part={speaker().count / most(stats().speakers)}
                color={color(speaker().speaker)}
              />
            )}
          </Each>
        </View>
      </Section>
    </Sheet>
  );
}

/** A language: how much there is in it, and its two lists with how far each is. */
function Language(props: { studio: Studio; language: GameLanguage; amount: string | undefined }): JSX.Element {
  const { studio } = props;
  const open = (part: "texts" | "voices") => studio.tongue.set({ part, tag: props.language.tag });
  return (
    <View
      role="group"
      accessibilityLabel={props.language.name}
      class="flex-row flex-wrap items-center gap-x-4 gap-y-2 rounded-(--radius-card) border border-border bg-card py-2.5 pr-2.5 pl-4"
    >
      <View class="min-w-36 flex-1">
        <Text class="truncate text-body font-medium text-foreground">{props.language.name}</Text>
        <Text class="truncate text-note text-faint">
          {props.language.damaged ? t("cannot be read") : [props.language.own && t("The language of the script"), props.amount].filter(Boolean).join(" · ")}
        </Text>
      </View>
      <View class="flex-row gap-2">
        <If when={!props.language.own}>
          <Part
            name={t("Texts")}
            language={props.language.name}
            done={done(props.language)}
            all={props.language.progress.texts}
            wrong={props.language.damaged ? t("cannot be read") : props.language.progress.outdated > 0 ? t("the script has changed") : undefined}
            onPress={() => open("texts")}
          />
        </If>
        <Part name={t("Voices")} language={props.language.name} done={props.language.recorded} all={props.language.wanted} onPress={() => open("voices")} />
      </View>
    </View>
  );
}

interface PartProps {
  name: string;
  language: string;
  done: number;
  all: number;
  /** What to look at in it. */
  wrong?: string;
  onPress: () => void;
}

function Part(props: PartProps): JSX.Element {
  const far = () => (props.all === 0 ? t("none") : share(props.done, props.all));
  return (
    <Base
      accessibilityLabel={phrases([props.language, props.name, far(), props.wrong])}
      onPress={props.onPress}
      class={`h-11 w-34 justify-center rounded-(--radius-control) border border-input bg-background px-3 transition-colors duration-120 hover:border-accent hover:bg-hover active:bg-press ${RING}`}
    >
      <View class="flex-row items-center gap-1.5">
        <Text class="flex-1 truncate text-note font-medium text-foreground">{props.name}</Text>
        <If when={props.wrong ?? (props.all > 0 && props.done === props.all)}>
          <Icon name={props.wrong ? "warning" : "check"} size="xs" class={props.wrong ? "tint-warning" : "tint-success"} />
        </If>
      </View>
      <Text class="truncate text-note text-faint tabular-nums">{far()}</Text>
    </Base>
  );
}

/** One number, large, and what it is of. */
function Figure(props: { value: string; what: string }): JSX.Element {
  return (
    <View class="min-w-44 flex-1 gap-0.5 rounded-(--radius-card) border border-border bg-card px-4 py-3">
      <Text class="text-heading font-semibold text-foreground tabular-nums">{props.value}</Text>
      <Text class="text-note text-muted-foreground">{props.what}</Text>
    </View>
  );
}

interface BarProps {
  title: string;
  detail: string;
  value: string;
  /** How long its bar is, from 0 to 1. */
  part: number;
  /** A color of the game's. */
  color?: string;
  onPress?: () => void;
}

/** A row with a bar under it, to compare it with the others. */
function Bar(props: BarProps): JSX.Element {
  const inside = () => (
    <>
      <View class="flex-row items-baseline gap-2.5">
        <Text class="min-w-0 shrink truncate text-body text-foreground">{props.title}</Text>
        <Text class="flex-1 truncate text-note text-faint tabular-nums">{props.detail}</Text>
        <Text class="text-body text-foreground tabular-nums">{props.value}</Text>
      </View>
      <View class="h-1 overflow-hidden rounded-full bg-muted">
        <View
          class={`h-full rounded-full ${props.color ? "" : "bg-accent"}`}
          style={{ width: `${Math.max(props.part * 100, props.part > 0 ? 1 : 0)}%`, ...(props.color ? { backgroundColor: props.color } : {}) }}
        />
      </View>
    </>
  );
  const row = "gap-2 rounded-(--radius-control) px-2.5 py-2";
  return (
    <If when={props.onPress} else={<View class={row}>{inside()}</View>}>
      {(press) => (
        <Base
          accessibilityLabel={`${props.title}, ${props.value}, ${props.detail}`}
          onPress={() => press()()}
          class={`${row} transition-colors duration-120 hover:bg-hover active:bg-press ${RING}`}
        >
          {inside()}
        </Base>
      )}
    </If>
  );
}
