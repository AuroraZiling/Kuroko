import { Image, Text, View } from "nsh";

import type { Player } from "../player";
import type { MapPicture } from "../runtime/protocol";
import { Icon } from "../ui";

/** What is behind everyone in a part of the story, over all of what it lies in. A picture still to be made says what it will show. */
export function Scenery(props: { player: Player; picture: MapPicture | null; small?: boolean }) {
  return (
    <View class="absolute inset-0 items-center justify-center bg-muted px-3">
      <If
        when={props.picture?.path}
        else={
          <If when={!props.small && props.picture?.description} else={<Icon name="gallery" class="tint-muted-foreground/60" />}>
            {(words) => (
              <Text class="text-center text-xs text-muted-foreground" style={{ numberOfLines: 4 }}>
                {words()}
              </Text>
            )}
          </If>
        }
      >
        {(path) => <Image src={props.player.url(path())} accessibilityElementsHidden class="absolute inset-0 object-cover" />}
      </If>
    </View>
  );
}
