export type Size = "sm" | "md" | "lg";
export type ButtonVariant = "default" | "primary" | "secondary" | "ghost" | "outline" | "soft" | "destructive" | "link";
export type BadgeVariant =
  | "default" | "secondary" | "outline" | "primary" | "success" | "warning" | "destructive" | "delta"
  | "coral" | "move" | "exercise" | "stand";
export interface SegOption<V extends string | number = string> { value: V; label: string; icon?: string; title?: string; disabled?: boolean; count?: number }
export interface TabOption<V extends string | number = string> { value: V; label: string; icon?: string; count?: number; disabled?: boolean }
export interface SelectOption<V extends string | number = string | number> {
  value: V; label: string; icon?: string; color?: string; description?: string; disabled?: boolean;
}
export interface Column<T = any> {
  key: string;
  title: string;
  width?: number | string;          // number = px; omitted = flexible
  minWidth?: number;
  align?: "left" | "right" | "center"; // default "left"; "right" also applies .tnum
  sortable?: boolean;
  sort?: (a: T, b: T) => number;    // ascending comparator; if absent compares row[key]
  format?: (row: T) => string | number; // default cell content when no #cell-<key> slot
  ellipsis?: boolean;               // default true
  headerTitle?: string;             // native title tooltip on header
}
export interface SortState { key: string; dir: "asc" | "desc" }
export interface MeterSegment { value: number; color: string; label?: string }
/** Data colour role (legacy names): move = apps (palette primary), stand = web (`--web`), exercise = positive. Numerals stay foreground. */
export type Tone = "move" | "exercise" | "stand" | "default";
/** Section header variant per page archetype (06-fitness §5) */
export type SectionVariant = "fitness" | "toolbar" | "anchor" | "numbered" | "plain";
export type ChipTone = Tone | "yellow" | "orange" | "blue" | "purple" | "gray";
