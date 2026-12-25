import type { JSX } from "nsh";
import { DataTable, type DataTableCell, type DataTableColumn, type DataTableRef } from "nsh/base";

import { t } from "../words";

export interface TableProps<T extends object> {
  label: string;
  columns: readonly DataTableColumn[];
  /** What each row shows, by the keys of the columns. */
  rows: readonly T[];
  /** The chosen row; `null` for none. */
  selected: number | null;
  ref?: (table: DataTableRef) => void;
  /** Hears the row that a press or the arrows come to. */
  onSelect: (row: number) => void;
  /** Hears Enter on a row and two presses in a row. */
  onOpen?: (row: number) => void;
  /** Draws the cells of columns that show more than text. */
  renderCell?: (cell: DataTableCell) => JSX.Element;
}

/** Many rows of the same kind, one of which is chosen. The arrows go through them. */
export function Table<T extends object>(props: TableProps<T>) {
  return (
    <DataTable
      ref={props.ref}
      accessibilityLabel={props.label}
      columns={props.columns as DataTableColumn[]}
      data={props.rows as T[]}
      rowHeight={36}
      headerHeight={32}
      rowHeader={false}
      columnSelectable={false}
      loopSelection={false}
      selection={props.selected === null ? null : { row: props.selected }}
      onSelectionChange={({ selection }) => {
        if (selection?.row != null) props.onSelect(selection.row);
      }}
      onRowActivate={({ row }) => props.onOpen?.(row)}
      onDoublePress={({ target }) => {
        if (target.row != null) props.onOpen?.(target.row);
      }}
      class="flex-1 focus-visible:outline-none"
      classes={{
        header: "border-b border-border",
        headerCell: "px-2.5 text-note font-medium text-muted-foreground",
        // Its edge shows once it is selected, and no words move.
        row: "border-y border-transparent transition-colors duration-120",
        rowHover: "bg-hover",
        rowSelected: "border-input bg-selected",
        cell: "px-2.5 text-body text-foreground",
        resizeHandle: "bg-border group-hover:bg-ring",
      }}
    />
  );
}
