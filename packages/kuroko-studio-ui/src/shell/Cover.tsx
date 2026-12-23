import { Image, type JSX, Text, View } from "nsh";
import { gameTheme, type ThemeInfo } from "kuroko-player-ui";

export interface CoverProps {
  title: string;
  /** The address of the game's picture, if it has one. */
  picture: string | null;
  look: ThemeInfo;
  class?: string;
}

/** A game from outside: its picture, or else its title in its own colors. */
export function Cover(props: CoverProps): JSX.Element {
  const colors = () => gameTheme(props.look).cssVars!.light as { [token: string]: string };
  return (
    <View
      accessibilityElementsHidden
      class={`aspect-video justify-end overflow-hidden ${props.class ?? ""}`}
      style={{ backgroundColor: colors()["stage"] }}
    >
      <If
        when={props.picture}
        else={
          <>
            <View class="absolute inset-x-0 bottom-0 h-1" style={{ backgroundColor: props.look.accent }} />
            <Text class="line-clamp-3 p-3 pb-4 text-body font-semibold text-balance" style={{ color: colors()["stage-foreground"] }}>
              {props.title}
            </Text>
          </>
        }
      >
        {(picture) => <Image src={picture()} class="absolute inset-0 object-cover" />}
      </If>
    </View>
  );
}
