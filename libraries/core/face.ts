import type { Color, PictureSource, Size, Table, Vector2, Vector4, Writing } from "./types.ts";

export interface Gradient { readonly from: string; readonly to: string; readonly angle: number }
export type Paint = string | Gradient;
export interface Shadow { readonly color: string; readonly blur: number; readonly x?: number; readonly y?: number }
export type Align = "start" | "middle" | "end";
export type Length = number | `${number}%` | `${number}px` | `${number}rem` | "auto";
export type Toward = "left" | "right" | "up" | "down";
export type Path = readonly (string | number)[];
export interface Room extends Size { readonly x?: number; readonly y?: number }
type Outline = { readonly stroke?: string; readonly strokeWidth?: number };
export type Off = false | null | undefined | "";

export interface Drawing {
  rect(x: number, y: number, width: number, height: number, look?: Outline & { readonly fill?: Paint; readonly radius?: number; readonly shadow?: Shadow }): void;
  circle(x: number, y: number, radius: number, look?: Outline & { readonly fill?: Paint; readonly shadow?: Shadow }): void;
  path(d: string, look?: Outline & { readonly fill?: string; readonly round?: boolean; readonly nonzero?: boolean }): void;
  line(x1: number, y1: number, x2: number, y2: number, look?: { readonly color?: string; readonly width?: number; readonly round?: boolean }): void;
  text(words: string | number, x: number, y: number, look?: {
    readonly color?: string; readonly size?: number; readonly align?: Align; readonly bold?: boolean; readonly digits?: boolean; readonly maxWidth?: number;
  }): void;
  checks(x: number, y: number, width: number, height: number, size: number, opacity?: number): void;
  image(picture: PictureSource, x: number, y: number, width: number, height: number, look?: { readonly opacity?: number }): void;
}

export interface Press { readonly type: string }
export interface Pull {
  readonly x: number; readonly y: number; readonly dx: number; readonly dy: number; readonly from: { readonly x: number; readonly y: number };
  readonly held: boolean; readonly shift: boolean; readonly value: ReturnType<JSON["parse"]>;
}
export type Handler = (event: Pull) => Table<unknown> | void;
export type Sets = { readonly [name: string]: ((pull: Pull) => unknown) | string | number | boolean | null | undefined | object };
export type Look = (look: Box) => Box;
export interface Limits { readonly format?: "default" | "percentage" | "duration"; readonly unit?: string; readonly min?: number; readonly max?: number; readonly step?: number; readonly from?: number }
type Cursor = "pointer" | "crosshair" | "grab" | "grabbing" | "text" | "ew-resize" | "ns-resize" | "Arrow" | "OperationNotAllowed" | "DragCopy" | "ResizeUpLeftDownRight" | "ResizeUpRightDownLeft";
export interface Edit extends Limits, Writing {
  readonly path?: Path; readonly text?: string; readonly below?: Path; readonly next?: Path; readonly previous?: Path; readonly words?: boolean;
}
export interface Box {
  id(id: string): this;
  child(child: Box | string | number): this;
  children(children: Iterable<Box | string | number>): this;
  ports(ends: Ends): this;
  hide(name: string): this;
  port(name: string, toward?: Toward): this;
  locked(): this;
  onPress(press: Press | Handler | Sets | false, options?: { readonly joins?: number }): this;
  onRightPress(press: Handler | Sets): this;
  onDrag(press: Press | Handler | Sets | Off, options?: { readonly follows?: boolean }): this;
  edit(name: string, edit?: Edit): this;
  hover(look: Look): this;
  active(look: Look): this;
  armed(look: Look): this;
  sent(look: Look, control?: string): this;
  cursor(name: Cursor): this;
  style(style: Table<unknown>): this;
  flex(): this;
  flex1(): this;
  grow(share?: number): this;
  shrink(share?: number): this;
  itemsCenter(): this;
  justifyCenter(): this;
  center(): this;
  gap(length: Length): this;
  width(length: Length): this;
  height(length: Length): this;
  size(width: Length, height?: Length): this;
  sizeFull(): this;
  minWidth(length: Length): this;
  padding(x: Length, y?: Length): this;
  paddingX(length: Length): this;
  absolute(): this;
  relative(): this;
  inset(length: Length): this;
  top(length: Length): this;
  bottom(length: Length): this;
  left(length: Length): this;
  right(length: Length): this;
  bg(color: Paint): this;
  opacity(share: number): this;
  rounded(length: Length): this;
  border(width: Length, color: string): this;
  overflowHidden(): this;
  color(color: string): this;
  fontSize(length: Length): this;
  fontFamily(name: string): this;
  truncate(): this;
}

export interface View {
  readonly scale: number;
  readonly center: Vector2;
  readonly matrix: readonly [number, number, number, number, number, number];
  at(point: Vector2): Vector2;
  from(place: Vector2): Vector2;
}
export interface Frame extends View { readonly box: Vector4 }
export interface Surfaces {
  linear(from: string, to: string, angle?: number): Gradient;
  round(n: number): number;
  point(place: Vector2): string;
  trail(points: readonly Vector2[], closed?: boolean): string;
  oval(middle: Vector2, across: number, up?: number): string;
  hex(color: Color | readonly number[]): string;
  fade(color: string, share: number): string;
  blend(from: string, to: string, share: number): string;
  view(room: Room, scale: number, center?: Vector2): View;
  fit(size: Size | Vector2, room: Room, rim?: number, center?: Vector2): Frame;
  within(place: Vector2, room: Room, rim?: number): Vector2;
  roundUp(n: number, steps?: readonly number[]): number;
  div(): Box;
  row(): Box;
  text(words: string | number | null | undefined): Box;
  svg(markup: string, size?: Partial<Size>): Box;
  image(picture: PictureSource, size: Size): Box;
  canvas(paint: (canvas: Size & { readonly draw: Drawing }) => void, size?: Partial<Size>): Box;
}

export interface Ends { readonly input?: string; readonly output?: string; readonly at?: number; readonly label?: string }
export interface Shade { readonly hue: number; readonly saturation: number; readonly value: number }
