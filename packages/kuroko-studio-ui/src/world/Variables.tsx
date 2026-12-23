import { computed, type JSX, signal, Text, View } from "nsh";
import { DataTable, type DataTableColumn, type DataTableSort } from "nsh/base";

import type { Json, VariableDecl, VariableType } from "../native/types";
import type { Studio } from "../studio";
import { Button, Dialog, Empty, Field, Heading, IconButton, Select, Switch, TextInput } from "../ui";

interface Variable {
  /** As scripts write it. */
  path: string;
  name: string;
  /** Kept across playthroughs. */
  kept: boolean;
  type: VariableType;
  value: Json;
  uses: number;
}

const COLUMNS: DataTableColumn[] = [
  { key: "path", title: "Name", width: 170, sortable: true, grow: 2 },
  { key: "type", title: "Type", width: 144, sortable: true },
  { key: "start", title: "Starts as", width: 96, grow: 1 },
  { key: "scope", title: "Lasts", width: 124, sortable: true },
  { key: "uses", title: "Used", width: 96, align: "end", sortable: true },
];

const TYPES: { value: VariableType; title: string; first: Json }[] = [
  { value: "int", title: "Whole number", first: 0 },
  { value: "float", title: "Number", first: 0 },
  { value: "bool", title: "Yes or no", first: false },
  { value: "string", title: "Text", first: "" },
  { value: "list", title: "List", first: [] },
];

/** Reads what was typed as a value of `type`; `undefined` when it is none. */
export function readValue(type: VariableType, text: string): Json | undefined {
  const words = text.trim();
  if (type === "string") return text;
  if (type === "bool") return words === "true" ? true : words === "false" ? false : undefined;
  if (type === "int") return /^-?\d+$/.test(words) ? Number(words) : undefined;
  if (type === "float") return words !== "" && Number.isFinite(Number(words)) ? Number(words) : undefined;
  try {
    const list = JSON.parse(words) as Json;
    return Array.isArray(list) ? list : undefined;
  } catch {
    return undefined;
  }
}

const show = (value: Json) => (typeof value === "string" ? value : JSON.stringify(value));
const NAME = /^[\p{L}_][\p{L}\p{N}_]*(\.[\p{L}_][\p{L}\p{N}_]*)*$/u;

/** Every variable the story counts on. */
export function Variables(props: { studio: Studio }): JSX.Element {
  const { studio } = props;
  const sort = signal<DataTableSort | null>({ key: "path", direction: "ascending" });
  const asked = signal<{ was: Variable | null } | null>(null);

  const variables = computed((): Variable[] => {
    const { manifest, uses } = studio.snapshot();
    const read = (declared: { [name: string]: VariableDecl }, kept: boolean) =>
      Object.entries(declared).map(([name, { type, default: value }]) => {
        const path = kept ? `persistent.${name}` : name;
        return { path, name, kept, type, value, uses: uses[path] ?? 0 };
      });
    const all = [...read(manifest.variables, false), ...read(manifest.persistent_variables, true)];
    const { key, direction } = sort() ?? { key: "path" };
    const by = (variable: Variable) =>
      key === "uses" ? variable.uses : key === "type" ? variable.type : key === "scope" ? Number(variable.kept) : variable.path;
    const sign = direction === "descending" ? -1 : 1;
    return all.sort((a, b) => {
      const [x, y] = [by(a), by(b)];
      return x === y ? a.path.localeCompare(b.path) : x < y ? -sign : sign;
    });
  });
  const rows = () =>
    variables().map((variable) => ({
      path: variable.path,
      type: TYPES.find((type) => type.value === variable.type)!.title,
      start: show(variable.value) || "empty",
      scope: variable.kept ? "Across games" : "One game",
      uses: variable.uses,
    }));
  const edit = (row: number) => {
    const variable = variables()[row];
    if (variable) asked.set({ was: variable });
  };

  return (
    <View class="flex-1">
      <Heading title="Variables" count={variables().length}>
        <Button size="sm" icon="plus" onPress={() => asked.set({ was: null })}>New variable</Button>
      </Heading>
      <If
        when={variables().length > 0}
        else={
          <Empty
            icon="variable"
            title="Remember what the reader did"
            hint="Count affection, keep promises, remember endings: scenes change variables with @set and ask them with @if."
          >
            <Button variant="primary" icon="plus" onPress={() => asked.set({ was: null })}>New variable</Button>
          </Empty>
        }
      >
        <Text class="px-4 pb-3 text-note text-muted-foreground">
          Rollback and saves put these back, except the ones that last across games.
        </Text>
        <DataTable
          accessibilityLabel="Variables"
          columns={COLUMNS}
          data={rows()}
          rowHeight={40}
          headerHeight={36}
          sort={sort()}
          onSortChange={(event) => sort.set(event.sort)}
          rowSelectable
          resizableColumns
          onRowActivate={({ row }) => edit(row)}
          onDoublePress={({ target }) => target.row != null && edit(target.row)}
          onRowPress={({ row }) => edit(row)}
          class="flex-1"
          classes={{
            header: "border-y border-border",
            headerCell: "px-4 text-note font-medium text-muted-foreground",
            row: "border-b border-border/60",
            rowHover: "bg-hover",
            rowSelected: "bg-chosen",
            cell: "px-4 text-body text-foreground",
            sortIndicator: "tint-accent",
          }}
        />
      </If>
      <Form studio={studio} asked={asked()} taken={variables().map((variable) => variable.path)} onClose={() => asked.set(null)} />
    </View>
  );
}

interface FormProps {
  studio: Studio;
  asked: { was: Variable | null } | null;
  taken: string[];
  onClose: () => void;
}

function Form(props: FormProps): JSX.Element {
  return (
    <Each of={props.asked ? [props.asked] : []} key={(asked) => asked}>
      {(asked) => <Fields {...props} was={asked().was} />}
    </Each>
  );
}

function Fields(props: FormProps & { was: Variable | null }): JSX.Element {
  const { studio, was } = props;
  const name = signal(was?.name ?? "");
  const type = signal<VariableType>(was?.type ?? "int");
  const text = signal(was ? show(was.value) : "0");
  const kept = signal(was?.kept ?? false);

  const path = () => (kept() ? `persistent.${name().trim()}` : name().trim());
  const problem = () => {
    if (name().trim() === "") return null;
    if (!NAME.test(name().trim())) return "Letters, digits and _ only, with dots between parts.";
    if (path() !== was?.path && props.taken.includes(path())) return "There is one of this name already.";
    return null;
  };
  const value = () => readValue(type(), text());
  const change = (next: string | null) => {
    if (next === null) return;
    type.set(next as VariableType);
    if (readValue(next as VariableType, text()) === undefined) text.set(show(TYPES.find((known) => known.value === next)!.first));
  };
  const place = (variable: { kept: boolean; name: string }) => [
    variable.kept ? "persistent_variables" : "variables",
    variable.name,
  ];
  const save = () => {
    const declared = { type: type(), default: value()! };
    const now = { kept: kept(), name: name().trim() };
    if (!studio.setManifest(place(now), declared)) return;
    if (was && was.path !== path()) studio.setManifest(place(was), null);
    props.onClose();
  };
  const remove = () => {
    if (was) studio.setManifest(place(was), null);
    props.onClose();
  };

  return (
    <Dialog
      open
      title={was ? was.path : "New variable"}
      action={was ? "Save" : "Create"}
      disabled={name().trim() === "" || problem() !== null || value() === undefined}
      onClose={props.onClose}
      onConfirm={save}
    >
      <View class="gap-4">
        <Field label="Name" problem={problem()} hint={was && was.uses > 0 ? `Scenes use it ${was.uses} times; a new name is not written there.` : undefined}>
          <TextInput label="Name" autoFocus={!was} mono value={name()} placeholder="affection.rin" onInput={name.set} />
        </Field>
        <Field label="Type">
          <Select label="Type" options={TYPES} value={type()} onChange={change} />
        </Field>
        <Field label="Starts as" problem={value() === undefined ? `Not a value of this type${type() === "list" ? ': write it as ["a", 1]' : ""}.` : null}>
          <If
            when={type() === "bool"}
            else={<TextInput label="Starts as" mono value={text()} invalid={value() === undefined} onInput={text.set} />}
          >
            <Select
              label="Starts as"
              options={[
                { value: "false", title: "No" },
                { value: "true", title: "Yes" },
              ]}
              value={text()}
              onChange={(next) => next !== null && text.set(next)}
            />
          </If>
        </Field>
        <Switch
          label="Lasts across games"
          hint={`Scripts write it as persistent.${name().trim() || "name"}.`}
          checked={kept()}
          onChange={kept.set}
        />
        <If when={was}>
          <View class="flex-row">
            <IconButton icon="trash" variant="danger" label="Remove this variable" onPress={remove} />
          </View>
        </If>
      </View>
    </Dialog>
  );
}
