// Every part of the player as a game may bring it itself.

import { Image, signal, Text, View } from "nsh";
import { Button } from "nsh/base";

import type {
  Action,
  BubbleProps,
  ChatProps,
  ChoiceProps,
  CustomUiApi,
  DialogueProps,
  HudProps,
  MenuProps,
  TitleProps,
} from "../src/runtime/game-ui";

function Does(props: { action: Action; name?: string }) {
  return (
    <Button
      accessibilityLabel={`${props.name ?? "own"} ${props.action.id}`}
      selected={props.action.on}
      disabled={!props.action.enabled}
      onPress={() => props.action.run()}
      class="rounded-(--radius) bg-primary px-4 py-2 disabled:opacity-45"
    >
      <Text class="text-primary-foreground">{props.action.label}</Text>
    </Button>
  );
}

function TitleScreen(props: TitleProps) {
  return (
    <View class="flex-1 items-center justify-center gap-4 bg-stage">
      {props.picture !== null && <Image src={props.picture} class="absolute inset-0 object-cover" />}
      <Text role="header" class="text-5xl text-stage-foreground">{`~ ${props.title()} ${props.version} ~`}</Text>
      <Text class="text-stage-foreground">{props.variables()["persistent.cleared"] ? "You came back" : "Welcome"}</Text>
      <View class="flex-row gap-3">
        <Each of={props.actions()} key={(action) => action.id}>
          {(action) => <Does action={action()} />}
        </Each>
      </View>
    </View>
  );
}

function DialogueBox(props: DialogueProps) {
  return (
    <View testID="own-box" class="absolute inset-x-10 bottom-10 gap-2 bg-card p-6">
      <Text class="text-card-foreground">{`${props.speaker()?.name ?? "Narrator"} (${props.finished() ? "over" : "speaking"}, ${props.text().length})`}</Text>
      <Text class="text-card-foreground">{`${props.read() ? "known" : "new"}, ${props.opacity()}`}</Text>
      {props.words({ color: "text-card-foreground", size: 30, mark: false })}
      <If when={props.face()}>{(draw) => <View testID="own-face">{draw()(90)}</View>}</If>
      <View class="flex-row gap-2" style={{ pointerEvents: "box-none" }}>
        <Each of={props.actions()} key={(action) => action.id}>
          {(action) => <Does action={action()} />}
        </Each>
      </View>
    </View>
  );
}

function SpeechBubble(props: BubbleProps) {
  const tail = () => (props.tail() ? `tail ${props.tail()!.side}` : "no tail");
  return (
    <View class="bg-card p-4">
      <Text class="text-card-foreground">{`own bubble of ${props.speaker()?.name ?? "nobody"}, ${tail()}`}</Text>
      {props.words({ color: "text-card-foreground" })}
    </View>
  );
}

function ChatScreen(props: ChatProps) {
  return (
    <View class="absolute inset-10 gap-2 bg-card p-4">
      <Text class="text-card-foreground">{`own phone with ${props.others().map(({ name }) => name).join(" and ")}`}</Text>
      <Each of={props.messages()} key={(message) => message.text}>
        {(message) => (
          <View>
            <Text class="text-card-foreground">{`${message().own ? "mine" : "theirs"}: ${message().text}`}</Text>
            {message().words()}
          </View>
        )}
      </Each>
    </View>
  );
}

function ChoiceList(props: ChoiceProps) {
  return (
    <View class="absolute right-10 top-10 gap-2">
      <If when={props.time()}>{(time) => <Text class="text-foreground">{`own clock ${time().seconds}`}</Text>}</If>
      {props.options.map((option) => (
        <Button accessibilityLabel={`own ${option.text}`} disabled={!option.enabled} onPress={option.choose} class="bg-card p-3">
          {option.words({ color: "text-card-foreground" })}
          {option.hint !== null && <Text class="text-muted-foreground">{option.hint}</Text>}
          {option.chosen && <Text class="text-muted-foreground">{`${option.text}, as before`}</Text>}
          {option.fallback && <Text class="text-muted-foreground">{`${option.text}, at the end`}</Text>}
        </Button>
      ))}
    </View>
  );
}

function GameMenu(props: MenuProps) {
  const own = signal(true);
  return (
    <View class="flex-1 gap-4 bg-background/90 p-8">
      <Text class="text-foreground">{`own menu: ${props.page()}, ${props.inStory() ? "story" : "title"}`}</Text>
      <View class="flex-row gap-2">
        <Each of={props.pages()} key={(page) => page.id}>
          {(page) => <Does action={page()} name="own page" />}
        </Each>
        <Button accessibilityLabel="own close" onPress={() => props.close()}>
          <Text class="text-foreground">Close</Text>
        </Button>
        <Button accessibilityLabel="own way" onPress={() => own.set(!own())}>
          <Text class="text-foreground">Mine</Text>
        </Button>
        <Button accessibilityLabel="own save into 1" onPress={() => props.save("1")}>
          <Text class="text-foreground">Save</Text>
        </Button>
        <Button accessibilityLabel="own faster" onPress={() => props.setPreferences({ text_speed: 90 })}>
          <Text class="text-foreground">{`speed ${props.preferences().text_speed}`}</Text>
        </Button>
      </View>
      <If when={own()} else={<View class="flex-1">{props.content()}</View>}>
        <Each of={props.saves()} key={(save) => save.slot}>
          {(save) => (
            <View>
              {save().picture(160)}
              <Text class="text-foreground">{`slot ${save().slot}: ${save().summary}`}</Text>
              <Button accessibilityLabel={`own mark on ${save().slot}`} onPress={() => props.mark(save().slot, { note: "Here", locked: !save().locked })}>
                <Text class="text-foreground">{`${save().note} ${save().locked ? "(kept)" : "(free)"}`}</Text>
              </Button>
            </View>
          )}
        </Each>
        <Each of={props.backlog()} key="index">
          {(line) => (
            <Button accessibilityLabel={`back to ${line().text}`} disabled={line().back === null} onPress={() => line().back?.()}>
              <Text class="text-foreground">{`${line().speaker ?? "-"}: ${line().text}`}</Text>
            </Button>
          )}
        </Each>
        <Text class="text-foreground">{`${props.gallery().endings.length} endings, ${props.gallery().replays.length} scenes`}</Text>
        <Text class="text-foreground">{`${props.map()?.parts.length ?? 0} places`}</Text>
        <Text class="text-foreground">{`${props.glossary().entries.length} of ${props.glossary().count} words`}</Text>
        <Each of={props.glossary().entries} key={(entry) => entry.title}>
          {(entry) => (
            <Button accessibilityLabel={`own entry ${entry().title}`} onPress={() => entry().open()}>
              <Text class="text-foreground">{`${entry().title}: ${entry().text.join(" / ")}`}</Text>
            </Button>
          )}
        </Each>
      </If>
    </View>
  );
}

function HudOverlay(props: HudProps) {
  return <Text class="absolute left-10 top-10 text-stage-foreground">{`own love ${props.variables()["love"]} of ${props.room().width}, ${props.readouts().map(({ label, value }) => `${label} ${value}`).join(" and ")}`}</Text>;
}

export function ownParts(api: CustomUiApi): void {
  api.title(TitleScreen);
  api.dialogue(DialogueBox);
  api.bubble(SpeechBubble);
  api.chat(ChatScreen);
  api.choices(ChoiceList);
  api.menu(GameMenu);
  api.hud(HudOverlay);
}
