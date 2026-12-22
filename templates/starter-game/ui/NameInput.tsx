import { signal, Text, View } from "nsh";
import { Button, Input } from "nsh/base";
import type { CallProps } from "kuroko/ui";

/** The register of the post office: asks for the player's name. */
export default function NameInput(props: CallProps) {
  const fallback = typeof props.args.default === "string" ? props.args.default : "";
  const longest = typeof props.args.maxLength === "number" ? props.args.maxLength : 16;
  const name = signal(fallback);
  const written = () => name().trim();
  const sign = () => {
    if (written() !== "") props.complete(written());
  };
  return (
    <View class="w-110 gap-6 rounded-(--radius-lg) border border-border bg-card p-8 shadow-xl">
      <View class="gap-1">
        <Text role="header" class="text-xl font-semibold text-card-foreground">
          Register of the Lantern Hill Post Office
        </Text>
        <Text class="text-base text-muted-foreground">Today's helper</Text>
      </View>
      <Input
        autoFocus
        accessibilityLabel="Your name"
        value={name()}
        maxLength={longest}
        placeholder="Your name"
        onChange={({ value }) => name.set(value)}
        onSubmit={sign}
        class="h-12 rounded-(--radius) border border-border bg-background px-4 text-xl text-foreground focus:border-primary"
      />
      <Button
        disabled={written() === ""}
        onPress={sign}
        class="h-12 items-center justify-center rounded-(--radius) bg-primary transition duration-120 hover:bg-primary/90 active:scale-97 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-45 motion-reduce:active:scale-100"
      >
        <Text class="text-base font-medium text-primary-foreground">Sign the page</Text>
      </Button>
    </View>
  );
}
