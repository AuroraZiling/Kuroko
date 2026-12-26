import { type Accessor, type JSX, Text, View } from "nsh";

import { Button, IconButton } from "../ui";
import { t } from "../words";

export interface ListedProps {
  label: string;
  values: readonly string[];
  /** What it says while nothing is in it. */
  empty: string;
  /** What a new one begins as. */
  onAdd: () => string;
  onChange: (values: string[]) => void;
  /** The control of one of them. */
  children: (value: Accessor<string>, put: (value: string) => void, label: string) => JSX.Element;
}

/** Several things in the order they are used, one below the other. */
export function Listed(props: ListedProps): JSX.Element {
  const rows = () => props.values.map((value, at) => ({ value, at }));
  const move = (at: number, by: number) => {
    const next = [...props.values];
    const [one] = next.splice(at, 1);
    next.splice(at + by, 0, one!);
    props.onChange(next);
  };
  return (
    <View role="group" accessibilityLabel={props.label} class="gap-1.5">
      <If when={rows().length === 0}>
        <Text class="h-9 pt-2 text-body text-faint">{props.empty}</Text>
      </If>
      <Each of={rows()} key={({ at }) => at}>
        {(row) => {
          const { at } = row();
          const name = { label: props.label, number: at + 1 };
          return (
            <View class="flex-row items-start gap-0.5">
              <View class="min-w-0 flex-1">
                {props.children(
                  () => row().value,
                  (value) => props.onChange(props.values.map((other, index) => (index === at ? value : other))),
                  t("%{label} %{number}", name),
                )}
              </View>
              <View class="h-9 flex-row items-center">
                <IconButton size="sm" icon="up" label={t("Move %{label} %{number} up", name)} disabled={at === 0} onPress={() => move(at, -1)} />
                <IconButton size="sm" icon="down" label={t("Move %{label} %{number} down", name)} disabled={at === props.values.length - 1} onPress={() => move(at, 1)} />
                <IconButton size="sm" icon="close" label={t("Take %{label} %{number} out", name)} onPress={() => props.onChange(props.values.filter((_, index) => index !== at))} />
              </View>
            </View>
          );
        }}
      </Each>
      <Button size="sm" icon="plus" class="self-start" onPress={() => props.onChange([...props.values, props.onAdd()])}>{t("Add one||to a list")}</Button>
    </View>
  );
}
