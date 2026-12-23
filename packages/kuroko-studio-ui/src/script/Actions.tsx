import { type JSX, Text, View } from "nsh";
import { StudioScript } from "kuroko/studio";

import type { Studio } from "../studio";
import { ButtonFace, Icon, IconButton, Menu } from "../ui";
import { CardForm } from "./CardForm";
import { directiveIcon, directiveName, directives, directiveTitle } from "./directives";
import { example } from "./insert";

/** What an option of a menu can do. */
export const OPTION_ACTIONS = ["jump", "set", "call"];
/** What can happen in the middle of a line. */
export const LINE_ACTIONS = ["show", "move", "hide", "camera", "fx", "se", "bgm", "bgs", "stop", "bg", "cg", "set"];

export interface ActionsProps {
  studio: Studio;
  /** The directives as they are written, with `;` between them. */
  source: string;
  allowed: readonly string[];
  onChange: (source: string) => void;
}

/** Directives that run one after another. */
export function Actions(props: ActionsProps): JSX.Element {
  const list = () => StudioScript.actions(props.source);
  const write = (actions: readonly string[]) => props.onChange(actions.join("; "));
  const known = directives.filter(({ name }) => props.allowed.includes(name));
  return (
    <View class="gap-3">
      <Each of={list()} key={(_, index) => index}>
        {(action, index) => (
          <View class="gap-2.5 rounded-(--radius-control) border border-border bg-muted/50 p-2.5">
            <View class="flex-row items-center gap-2">
              <Icon name={directiveIcon(directiveName(action()))} size="sm" class="tint-muted-foreground" />
              <Text class="flex-1 text-note font-medium text-foreground">{directiveTitle(directiveName(action()))}</Text>
              <IconButton
                size="sm"
                icon="close"
                label={`Remove ${directiveTitle(directiveName(action())).toLowerCase()}`}
                onPress={() => write(list().filter((_, other) => other !== index()))}
              />
            </View>
            <CardForm
              studio={props.studio}
              source={action()}
              onChange={(source) => write(list().map((before, other) => (other === index() ? source : before)))}
            />
          </View>
        )}
      </Each>
      <Menu
        commands={known.map((directive) => ({
          label: directiveTitle(directive.name),
          icon: directiveIcon(directive.name),
          run: () => {
            const added = example(props.studio, directive);
            const now = list();
            // Nothing runs after a jump.
            const last = now.at(-1);
            const at = last !== undefined && directiveName(last) === "jump" ? now.length - 1 : now.length;
            write([...now.slice(0, at), added, ...now.slice(at)]);
          },
        }))}
        trigger={
          <ButtonFace size="sm" icon="plus" class="self-start">
            Add what happens
          </ButtonFace>
        }
      />
    </View>
  );
}
