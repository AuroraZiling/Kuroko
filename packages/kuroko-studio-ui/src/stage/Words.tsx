import { type Accessor, cleanup, type Edges, type JSX, signal, View, type ViewRef } from "nsh";
import { Button, Input } from "nsh/base";
import { follow, FrameContext, type Player, type Retouch } from "kuroko-player-ui";

import { say, RING } from "../ui";
import { t } from "../words";
import type { Rehearsal, Words } from "./rehearsal";
import { EDGE, edge, Tag } from "./Tag";

/** How long the writer rests before the script has what they typed. */
const REST_MS = 300;

/** What is said on the stage, to type over where it stands. */
export class Writing implements Retouch {
  readonly #rehearsal: Rehearsal;
  readonly over: Retouch["over"];
  readonly #draft = signal<string | null>(null);
  /** What keeps the draft out of the script. */
  readonly #wrong = signal<string | null>(null);
  #words: Words | null = null;
  /** What the script has. */
  #written = "";
  #rest: number | undefined;

  constructor(rehearsal: Rehearsal, player: Player, font: Accessor<string>) {
    this.#rehearsal = rehearsal;
    const writing = this;
    this.over = (inset) => <Layer writing={writing} rehearsal={rehearsal} player={player} font={font} inset={inset} />;
    // The story went on, or the caret did.
    follow(player.view, () => {
      if (this.#words !== null && !this.#words.here()) this.#leave();
    });
    // Whoever leaves the script has written what they typed.
    follow(() => rehearsal.retouched(), (mine) => void (mine || this.end(true)));
    cleanup(() => this.end(true));
  }

  get draft(): Accessor<string | null> {
    return () => (this.#rehearsal.retouched() ? this.#draft() : null);
  }
  get wrong(): Accessor<string | null> {
    return this.#wrong;
  }

  begin(): void {
    if (this.#words !== null) return;
    const words = this.#rehearsal.words();
    if (words === null) {
      say({ title: t("These words are said somewhere else"), detail: t("The choice shows the last line before it. Change it in the script.") });
      return;
    }
    this.#words = words;
    this.#written = words.text;
    this.#draft.set(words.text);
  }

  type(words: string): void {
    this.#draft.set(words);
    this.#wrong.set(null);
    clearTimeout(this.#rest);
    this.#rest = setTimeout(() => this.#write(true), REST_MS);
  }

  /** Stops typing: what was typed stays, or what was there comes back. Whether it could. */
  end(keep: boolean): boolean {
    if (this.#words === null) return true;
    if (!keep) this.#draft.set(this.#words.text);
    // A line without words is one that nobody meant to write.
    else if (this.#draft()?.trim() === "") this.#draft.set(this.#written);
    if (!this.#write(false)) return false;
    this.#leave();
    return true;
  }

  #leave(): void {
    clearTimeout(this.#rest);
    this.#words = null;
    this.#draft.set(null);
    this.#wrong.set(null);
  }

  /** Writes the draft into the script. While it is being typed a tag may still be open. */
  #write(typing: boolean): boolean {
    clearTimeout(this.#rest);
    const draft = this.#draft();
    if (this.#words === null || draft === null || draft === this.#written) return true;
    if (typing && draft.trim() === "") return true;
    try {
      this.#words.write(draft);
      this.#written = draft;
      return true;
    } catch (error) {
      if (!typing) this.#wrong.set(error instanceof Error ? error.message : String(error));
      return false;
    }
  }
}

interface LayerProps {
  writing: Writing;
  rehearsal: Rehearsal;
  player: Player;
  font: Accessor<string>;
  /** Where the words begin, in interface points. */
  inset: Accessor<Edges>;
}

/** Lies over the words as large as the window's own points are: an edge and a caret keep their width on a small stage. */
function Layer(props: LayerProps): JSX.Element {
  const { writing, rehearsal, player } = props;
  const frame = FrameContext();
  const room = signal({ width: 0, height: 0 });
  const scale = () => frame().scale;
  const theme = () => player.game().theme;
  const said = () => ["line", "choice"].includes(player.view()?.beat.type ?? "");
  const mine = () => rehearsal.retouched();
  /** Beside anything but the script a press leads to what has the words there, or is one on the stage. */
  const pressed = () => mine() || rehearsal.aside() !== null;
  let button: ViewRef | undefined;
  const end = (keep: boolean) => {
    if (writing.end(keep)) requestAnimationFrame(() => button?.focus());
  };
  return (
    <View
      class="flex-1"
      style={{ pointerEvents: "box-none" }}
      onLayout={({ bounds }) => room.set({ width: bounds.size.width, height: bounds.size.height })}
    >
      <If when={room().width > 0 && !rehearsal.playing() && said() && pressed()}>
        <View
          class="absolute top-0 left-0"
          style={{
            pointerEvents: "box-none",
            width: room().width * scale(),
            height: room().height * scale(),
            transformOrigin: "top left",
            transform: [{ scale: 1 / scale() }],
          }}
        >
          <If
            when={writing.draft() !== null}
            else={
              <Button
                ref={(view) => {
                  button = view;
                }}
                accessibilityLabel={mine() ? t("Change the words") : rehearsal.aside()?.does()}
                onPress={() => (mine() ? writing.begin() : rehearsal.press())}
                class={`group flex-1 items-end rounded-(--radius-card) p-1 ${mine() ? "cursor-text" : ""} ${edge(false)} ${RING}`}
              >
                <Tag label={mine() ? t("Type here") : (rehearsal.aside()?.does() ?? "")} />
              </Button>
            }
          >
            <View
              class={`flex-1 items-end rounded-(--radius-card) p-1 ${props.inset().bottom > 0 ? "justify-end" : ""} ${edge(true)}`}
            >
              <Input
                accessibilityLabel={t("The words")}
                accessibilityHint={t("Enter keeps them, Escape leaves them as they were")}
                // The words hold tags and names, which are not to be corrected.
                autoCorrect={false}
                multiline
                submitBehavior="submit"
                autoFocus
                value={writing.draft() ?? ""}
                onChange={({ value }) => writing.type(value)}
                onSubmit={() => end(true)}
                onBlur={() => writing.end(true)}
                onKeyPress={({ key }) => {
                  if (key === "Escape") end(false);
                }}
                class={`absolute bg-transparent text-dialogue-foreground outline-none ${props.font()}`}
                style={{
                  top: props.inset().top * scale() - EDGE,
                  left: props.inset().left * scale() - EDGE,
                  right: props.inset().right * scale() - EDGE,
                  bottom: Math.max(props.inset().bottom * scale() - EDGE, 0),
                  fontSize: theme().dialogue_font_size * scale(),
                  lineHeight: theme().dialogue_font_size * theme().line_height * scale(),
                }}
              />
              <Tag held wrong={writing.wrong() !== null} label={writing.wrong() ?? t("Enter keeps it, Esc leaves it as it was")} />
            </View>
          </If>
        </View>
      </If>
    </View>
  );
}
