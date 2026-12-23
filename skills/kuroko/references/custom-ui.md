# Screens and functions of the game's own

The player already has the title, dialogue, menus, HUD, saves, backlog, settings and gallery, all styled by
`theme.json`. Write TSX only for what is special to the game: a name to enter, a map, a puzzle.

A call leaves the story, gets JSON, returns JSON, and the story goes on. Declare it, and `check` and `playtest` know it
before the screen exists:

```json
{
  "calls": {
    "ui:NameInput": {
      "kind": "ui",
      "module": "./NameInput.tsx",
      "args_schema": { "maxLength": { "type": "int", "optional": true } },
      "returns_schema": { "type": "string" },
      "mock_return": "Yuma"
    },
    "logic:roll_check": {
      "kind": "logic",
      "module": "./logic.ts",
      "args_schema": { "dc": { "type": "int" } },
      "returns_schema": { "type": "bool" },
      "mock_return": true
    }
  }
}
```

```markdown
@call ui:NameInput(maxLength=12) -> player.name
@call logic:roll_check(dc=12) -> passed
```

Types are those of variables. A call that returns something needs a `mock_return`: `playtest` uses it, and so does the
player while the screen is missing. Where the story goes by the result, list the others that matter too, such as
`"mock_return": "lost", "other_mock_returns": ["won", "fled"]`: a sweep tries them all, or it calls what is behind them
unreached. Of a `bool` it tries both without that.

## A screen

`ui:Name` shows the default export of its module, a component of [Native Shell](https://nsh.dev):

```tsx
import { signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import type { CallProps } from "kuroko/ui";

export default function NameInput(props: CallProps) {
  const name = signal("");
  return (
    <View class="w-96 gap-4 rounded-(--radius-lg) bg-card p-6">
      <Input autoFocus accessibilityLabel="Your name" value={name()} onChange={({ value }) => name.set(value)} />
      <Button disabled={name().trim() === ""} onPress={() => props.complete(name().trim())} class="h-11 bg-primary">
        <Text class="text-primary-foreground">Done</Text>
      </Button>
    </View>
  );
}
```

- `props.args`: the arguments. `props.variables`: the story's variables, to read. `props.complete(value)`: ends the
  call; a value that does not fit `returns_schema` leaves the screen open. `props.language`: the language the story is
  told in, such as `ja`, for words of the screen's own.
- A component runs once. Read signals and props inside the JSX; do not take props apart.
- The screen stands over the dimmed stage. Lay it out for 1280 × 720; the player scales it.
- Colors come from the game's theme: `bg-card`, `text-card-foreground`, `bg-muted`, `text-muted-foreground`,
  `border-border`, `bg-primary`, `text-primary-foreground`, `outline-ring`, `rounded-(--radius)`.
- Pictures and fonts of a screen's own are files in `ui/` that it imports: `import map from "./map.png"` for
  `<Image src={map} />`, `import brush from "./Brush.ttf"` for `style={{ fontFamily: brush }}`. Every export has them.
- Every screen has a way out by keyboard and by touch.

## A function

`logic:name` runs the export `name` of its module with the arguments, and may be `async`:

```ts
export function roll_check({ dc }: { [name: string]: unknown }): boolean {
  return Math.ceil(Math.random() * 20) >= (dc as number);
}
```

The result is stored in the story, so going back and loading never roll again. A player who goes back passes over the
call; reading on from before it runs it anew.

## A HUD

Values in a corner need no code: `hud.items` in `theme.json`. For more, `ui/HudOverlay.tsx` takes the HUD's place:

```tsx
import { Text, View } from "nsh";
import type { HudProps } from "kuroko/ui";

export default function HudOverlay(props: HudProps) {
  return (
    <View class="absolute right-6 top-5">
      <Text class="text-dialogue-foreground">{`Love ${props.variables()["affection.rin"]}`}</Text>
    </View>
  );
}
```

It only shows. The story changes variables; a screen that should change one returns a value. `props.language()` is the
language the story is told in.

## Checking

`kuroko check` type-checks `ui/` with the `nsh` command and reports its findings with the others, in place. What it
generates is in `.kuroko/`, which does not belong in version control.
