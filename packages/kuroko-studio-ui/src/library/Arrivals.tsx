import { type Accessor, type JSX, Scroll, Text, View } from "nsh";
import type { Layer } from "kuroko-player-ui";

import { keyFor, urlOf } from "../files";
import type { Studio } from "../studio";
import { Dialog, Icon, type TabItem, Tabs, TextInput } from "../ui";
import { t, tn } from "../words";
import { type Arrival, type Arriving, type Asked, type Does, nameOf } from "./arriving";
import { Picture } from "./Lift";

/** What becomes of files whose names are taken. Nothing is written before the writer has said it, and nothing if they do not. */
export function Arrivals(props: { studio: Studio }): JSX.Element {
  const { arriving } = props.studio;
  const asked = arriving.asked;
  const count = () => asked()?.arrivals.length ?? 0;
  const title = () => {
    const now = asked();
    if (now === null) return "";
    if (now.only) return t("Another file for %{name}?", { name: now.arrivals[0]!.there?.key ?? now.arrivals[0]!.key });
    return tn(count(), "Take in %{count} file: %{where}", "Take in %{count} files: %{where}", { where: now.receiver.title });
  };
  return (
    <Dialog
      open={asked() !== null}
      wide
      title={title()}
      message={asked()?.stale ? t("Something there was changed meanwhile. This is how it is now.") : asked()?.only ? asked()!.receiver.about : undefined}
      action={asked()?.only ? t("Replace") : t("Take in")}
      disabled={arriving.count() === 0 || arriving.troubles().some((trouble) => trouble !== null)}
      onClose={() => arriving.cancel()}
      onConfirm={() => arriving.confirm()}
    >
      <If when={asked()}>
        {(asked) => (
          <Scroll class="max-h-90 -mx-2">
            <View class="gap-1 px-2">
              <Each of={asked().arrivals as Arrival[]} key={({ from }, at) => `${at} ${from}`}>
                {(arrival, at) => <Row arriving={arriving} asked={asked} arrival={arrival()} at={at()} />}
              </Each>
            </View>
          </Scroll>
        )}
      </If>
    </Dialog>
  );
}

const ways = ({ there }: Arrival): TabItem<Does>[] => [
  { value: "both", label: t("Keep both") },
  // Two files of one name cannot replace each other.
  ...(there === null ? [] : [{ value: "replace" as const, label: t("Replace") }]),
  { value: "skip", label: t("Leave out") },
];

interface RowProps {
  arriving: Arriving;
  asked: Accessor<Asked>;
  arrival: Arrival;
  at: number;
}

function Row(props: RowProps): JSX.Element {
  const { arriving, asked } = props;
  const { pictured } = asked().receiver;
  const arrival = () => props.arrival;
  const trouble = () => arriving.troubles()[props.at] ?? null;
  const says = () => {
    const { there, twin, key, does } = arrival();
    if (does === "add") return t("Scripts call it %{name}.", { name: key });
    if (key === "") return t("Its name has no letters scripts could use.");
    if (there !== null) return [t("The game has “%{name}” already.", { name: there.key }), there.uses].filter(Boolean).join(" ");
    return twin ? t("Another of these files is called %{name} too.", { name: key }) : "";
  };
  return (
    <View class="gap-2 border-b border-border py-2.5 last:border-b-0" role="group" accessibilityLabel={arrival().name}>
      <View class="flex-row items-center gap-3">
        <If when={pictured}>
          <If when={arrival().there}>
            {(there) => (
              <>
                <Shown layers={there().layers} label={t("Now")} />
                <Icon name="next" size="sm" class="tint-faint" />
              </>
            )}
          </If>
          <Shown layers={[{ url: urlOf(arrival().from) }]} label={arrival().there === null ? "" : t("The new one")} />
        </If>
        <View class="min-w-0 flex-1 gap-0.5">
          <Text class="truncate text-body font-medium text-popover-foreground">{arrival().name}</Text>
          <Text class="text-note text-muted-foreground">{says()}</Text>
        </View>
      </View>
      <If when={!asked().only && arrival().does !== "add"}>
        <View class="flex-row items-center gap-2">
          <Tabs label={t("What becomes of %{name}", { name: arrival().name })} items={ways(arrival())} value={arrival().does} onChange={(does) => arriving.decide(props.at, { does })} />
          <If when={arrival().does === "both"}>
            <TextInput
              class="min-w-0 flex-1"
              label={t("Name for %{name}", { name: arrival().name })}
              value={arrival().other}
              invalid={trouble() !== null}
              onInput={(other) => arriving.decide(props.at, { other })}
            />
          </If>
        </View>
        <If when={arrival().does === "both"}>
          <Text accessibilityLiveRegion="polite" class={`text-note ${trouble() === null ? "text-faint" : "text-destructive"}`}>
            {trouble() === "none"
              ? t("It needs a name with letters or digits.")
              : trouble() === "taken"
                ? t("Something is called %{name} already.", { name: nameOf(arrival()) ?? keyFor(arrival().other) })
                : t("Scripts call it %{name}.", { name: nameOf(arrival()) ?? "" })}
          </Text>
        </If>
      </If>
    </View>
  );
}

function Shown(props: { layers: Layer[]; label: string }): JSX.Element {
  return (
    <View class="gap-0.5">
      <Picture whole layers={props.layers} icon="image" class="h-13.5 w-24 rounded-(--radius-control)" />
      <If when={props.label}>{(label) => <Text class="text-center text-note text-faint">{label()}</Text>}</If>
    </View>
  );
}
