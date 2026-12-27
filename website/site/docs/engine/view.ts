import type { Act, Body, Card, Config, Drawing, Face, Results } from "../../../../src/types.ts";
import type { Drawing as Pen, Edit, Paint, Toward, Writing } from "../../../../libraries/core/index.ts";

export type Pair = [number, number];
export type Area = [number, number, number, number];
export type Places = Record<string, number[]>;
export interface End { node: string; port: string }
export interface Wire { from: End; to: End; late?: boolean }
export interface Group { id: string; name: string; members: string[]; inputs: Record<string, End>; outputs: Record<string, End>; path: string[] }
export interface Lead { from: number[]; to: number[]; outlet?: Toward; inlet?: Toward; cards?: number[][]; live?: boolean; misfit?: boolean; selected?: boolean; hovered?: boolean; strands?: boolean }
export interface Route { coats: { d: string; color: string; opacity: number }[]; outlet: number; plug: number }
export interface Port { name: string; at: Pair; bare?: boolean; toward?: Toward; hidden?: boolean; role?: string; unused?: boolean; spare?: boolean }
export interface Box { at: Area; children?: Box[]; text?: Area; single?: boolean; lines?: [string, Area][] }
export interface CardInfo { name?: string; icon?: string; accent?: number }
export interface Terminals { size: number[]; inputs: Port[]; outputs: Port[] }
export interface Layout extends Terminals {
  title: string; whole: string; inner: Pair; rails: Pair; hubs: Pair; window?: Area; facts?: CardInfo; error?: string;
  legends: { input: boolean; index: number; lines: string[]; at: Area }[];
  root?: Box; pieces: { path: string; at: Area; made: Box }[];
}
export interface PanelView {
  size: Pair; lines: string; names: string[]; print: number[];
  titles: { zone: number; name: string; at: Area; size: number }[];
  pieces: { node: string; key: string; at: Area; head: number; made?: { face: number; scale: number; size: Pair; item: Box } }[];
}
export type Rect = { op: "rect"; x: number; y: number; width: number; height: number } & NonNullable<Parameters<Pen["rect"]>[4]>;
export type Path = { op: "path"; d: string } & NonNullable<Parameters<Pen["path"]>[1]>;
export type Label = { op: "text"; x: number; y: number; text: string | number; code?: boolean } & NonNullable<Parameters<Pen["text"]>[3]>;
export type Ref<T> = T | number;
export type Canvas = Omit<NonNullable<Body["canvas"]>, "commands"> & { commands: Ref<Rect | Path | Label>[]; clip?: number[] };
export interface Shade { color: string; offset: { x: number; y: number }; blur_radius: number; spread_radius?: number; inset?: boolean }
export interface Style {
  bg?: Paint; box_shadow?: Shade[]; text?: { font_family?: string; white_space?: string; line_height?: number; [key: string]: unknown };
  corner_radii?: object; border_widths?: object; border_color?: string; opacity?: number; overflow?: object; mouse_cursor?: string;
}
interface Hit { at?: Pair; size?: Pair; d?: string; reach?: number; filled?: boolean }
export type Action = Act & { area?: Hit; path?: string; rules?: Edit; text?: string; value?: unknown; monitor?: unknown; follows?: boolean };
export interface Field {
  binding: string; language?: string;
  page?: Writing & { sheet?: boolean; monospace?: boolean; size?: number; wrap?: boolean; shows?: { blank?: string; text: string }[] };
}
export interface Picture { pixels: number; columns: number; rows: number; markup?: string }
export interface Print { bytes: Uint8Array; columns: number; rows: number }
export interface Part extends Pick<Body, "id" | "port" | "shows"> {
  children?: Ref<Part>[]; text?: string; style?: Ref<Style>; canvas?: Canvas; image?: Ref<Picture>; words?: Field;
  locked?: boolean; block?: Hit; press?: Action; rightPress?: Action; drag?: Action; edit?: Action;
}
type Surface = { [K in keyof Card]: Ref<Part> };
export interface Display extends Pick<Drawing, "parts" | "moving"> {
  card: Surface; faces: (Omit<Face, "surface"> & { surface: Surface })[];
  counts?: Record<string, number>[]; driven?: Results; error?: string;
}
export interface Sign { name: string; icon?: string; kind?: string; color: string; ink: string; lost?: boolean; arrow: string }
export type Angles = Record<string, number[]>;
export interface Held {
  id: string; values: Config; inputs: Set<string>; grown?: number; sign?: Sign; locked(part: Part): boolean;
}
export interface PanelDesk {
  displays: Record<string, Display>;
  interfaces: Record<string, { inputs: object; config: Config }>;
  node(id: string): { config: Config };
  sign(id: string): Sign | undefined;
}
export interface Control extends HTMLElement { $part: Part; $held: Held }
export interface Jack extends HTMLElement { dataset: DOMStringMap & { port: string; side: "input" | "output"; toward?: Toward } }
