import { type JSX, Text, View } from "nsh";

import { actionsOf } from "../native/script";
import type { Studio } from "../studio";
import { ButtonFace, Icon, IconButton, Menu } from "../ui";
import { t } from "../words";
import { CardForm } from "./CardForm";
import { among, directiveIcon, directiveName, directiveTitle, LEADS, sourceIcon } from "./directives";
import { example } from "./insert";

/** What can happen in the middle of a line. */
export const LINE_ACTIONS = ["show", "move", "hide", "prop", "camera", "fx", "se", "bgm", "bgs", "stop", "bg", "cg", "hud"];
/** What an option can do before it leads on. */
export const OPTION_ACTIONS = ["set", "random", "local", "call"];

export interface ActionsProps {
  studio: Studio;
  /** The directives as they are written, with `;` between them. */
  source: string;
  allowed: readonly string[];
  /** What the button says that adds one. */
  label?: string;
  onChange: (source: string) => void;
}

/** Directives that run one after another. */
export function Actions(props: ActionsProps): JSX.Element {
  const list = () => actionsOf(props.source);
  const write = (actions: readonly string[]) => props.onChange(actions.join("; "));
  return (
    <View class="gap-3">
      <Each of={list()} key={(_, index) => index}>
        {(action, index) => {
          const remove = () => (
            <IconButton
              size="sm"
              icon="close"
              label={t("Remove %{directiveName}", { directiveName: directiveTitle(directiveName(action())).toLowerCase() })}
              onPress={() => write(list().filter((_, other) => other !== index()))}
            />
          );
          const form = () => (
            <CardForm
              studio={props.studio}
              source={action()}
              onChange={(source) => write(list().map((before, other) => (other === index() ? source : before)))}
            />
          );
          return (
            <If
              when={directiveName(action()) === "set"}
              else={
                <View class="gap-2.5 rounded-(--radius-control) border border-border bg-muted/50 p-2.5">
                  <View class="flex-row items-center gap-2">
                    <Icon name={sourceIcon(action())} size="sm" class="tint-muted-foreground" />
                    <Text class="flex-1 text-note font-medium text-foreground">{directiveTitle(directiveName(action()))}</Text>
                    {remove()}
                  </View>
                  {form()}
                </View>
              }
            >
              {/* An assignment says by itself what it is. */}
              <View class="flex-row items-start gap-1">
                <View class="min-w-0 flex-1">{form()}</View>
                <View class="h-9 justify-center">{remove()}</View>
              </View>
            </If>
          );
        }}
      </Each>
      <Menu
        commands={among(props.allowed).map((directive) => ({
          label: directiveTitle(directive.name),
          icon: directiveIcon(directive.name),
          run: () => {
            const added = example(props.studio, directive);
            const now = list();
            const last = now.at(-1);
            const at = last !== undefined && LEADS.includes(directiveName(last)) ? now.length - 1 : now.length;
            write([...now.slice(0, at), added, ...now.slice(at)]);
          },
        }))}
        trigger={
          <ButtonFace size="sm" icon="plus" class="self-start">
            {props.label ?? t("Add what happens")}
          </ButtonFace>
        }
      />
    </View>
  );
}
