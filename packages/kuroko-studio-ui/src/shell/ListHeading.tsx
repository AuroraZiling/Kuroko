import type { JSX } from "nsh";

import type { Studio } from "../studio";
import { Heading, IconButton } from "../ui";
import { t } from "../words";
import { toggleList } from "./lists";

/** The top of a list beside the rail: its commands, and the way to close it. */
export function ListHeading(props: { studio: Studio; title: string; count?: number; children?: JSX.Element }): JSX.Element {
  return (
    <Heading title={props.title} count={props.count}>
      {props.children}
      <IconButton icon="close" size="sm" label={t("Hide the list")} keys="mod+b" onPress={() => toggleList(props.studio)} />
    </Heading>
  );
}
