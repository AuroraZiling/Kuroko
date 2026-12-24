import { type JSX, Text, View } from "nsh";

import type { Studio } from "../studio";
import { Button, Icon } from "../ui";
import { t, tn } from "../words";

/** Lines without an id: neither a translation nor a voice can be told to be theirs. */
export function Unnamed(props: { studio: Studio; what: string }): JSX.Element {
  const { studio } = props;
  const count = () => studio.ask<number>((project) => project.unnamed());
  return (
    <If when={count() > 0}>
      <View class="flex-row items-center gap-3 border-b border-border bg-muted px-4 py-2.5">
        <Icon name="info" size="sm" class="tint-muted-foreground" />
        <Text class="flex-1 text-note text-pretty text-foreground">
          {`${tn(count(), "One text has no id yet and is not here.", "%{count} texts have no id yet and are not here.")} ${props.what}`}
        </Text>
        <Button size="sm" onPress={() => studio.nameLines()}>{t("Give them ids")}</Button>
      </View>
    </If>
  );
}
