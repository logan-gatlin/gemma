import type { Color, Face, Hand, Kind, Literal, PictureSource, Port, Size, Sound, Table, Vector2, Vector4, Writing } from "./types.ts";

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

export type Outlet = "sound" | "microphone" | "camera" | "midi" | "midiInput" | "serial" | "pad" | "screen" | "screenOutput" | "window";
export interface Press { readonly type: string }
export interface Pull {
  readonly x: number; readonly y: number; readonly dx: number; readonly dy: number; readonly from: { readonly x: number; readonly y: number };
  readonly held: boolean; readonly shift: boolean; readonly value: ReturnType<JSON["parse"]>;
}
export type Sets = { readonly [name: string]: ((pull: Pull) => unknown) | string | number | boolean | null | undefined | object };
export interface Named extends Press { readonly type: "action"; readonly name: string }
export type Look = (look: Box) => Box;
export interface Limits { readonly format?: "default" | "integer" | "percentage" | "duration"; readonly unit?: string; readonly min?: number; readonly max?: number; readonly step?: number; readonly from?: number }
type Cursor = "pointer" | "crosshair" | "grab" | "grabbing" | "text" | "ew-resize" | "ns-resize" | "Arrow" | "OperationNotAllowed" | "DragCopy" | "ResizeUpLeftDownRight" | "ResizeUpRightDownLeft";
export interface Edit extends Limits, Writing {
  readonly path?: Path; readonly text?: string; readonly action?: string; readonly below?: Path; readonly next?: Path; readonly previous?: Path; readonly words?: boolean;
}
export interface Box {
  id(id: string): this;
  child(child: Box | string | number): this;
  children(children: Iterable<Box | string | number>): this;
  ports(ends: Ends): this;
  port(name: string, toward?: Toward): this;
  locked(): this;
  onPress(press: Press | Sets | false, options?: { readonly joins?: number }): this;
  onRightPress(press: Named | Sets): this;
  onDrag(press: Press | Sets | Off, options?: { readonly follows?: boolean }): this;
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

export interface Part { readonly type: string; readonly width?: number; readonly height?: number }
export interface Slot extends Part { readonly width: number; readonly height: number }
export interface Ends { readonly input?: string; readonly output?: string; readonly at?: number }
type Gap = "joined" | "tight" | "normal" | "section" | number;
export interface Pane { readonly label?: string; readonly width?: number; readonly height?: number; readonly size?: number; readonly inset?: number; readonly unused?: boolean }
export interface Field extends Pane, Limits { readonly path?: Path; readonly action?: string; readonly span?: Vector2; readonly note?: string; readonly fault?: string | null; readonly press?: Press; readonly sign?: (p: Tools, now: { readonly value: number; readonly color: string }) => void }
export interface Choices { readonly label?: string; readonly options?: Iterable<string | number | boolean | null>; readonly labels?: readonly string[] }
export interface Widgets {
  fixed(width: number, height: number, drawing: Box): Slot;
  fill(size: Partial<Size>, drawing: Box): Slot;
  field(drawing: Box): Slot;
  set(name: string, value: unknown): Press;
  hold(name: string): Press;
  flick(name: string): Press;
  flip(name: string): Press;
  learn(name: string, wish?: { readonly part?: string; readonly device?: string }): Press;
  window(name: string, monitor: string): Press;
  sign(name: string, options?: { readonly top?: number }): Box;
  device(name: string, kind?: Outlet): Press;
  file(name: string, options?: { readonly filters?: readonly (readonly [string, readonly string[]])[] }): Press;
  folder(name: string): Press;
  target(name: string, endings?: readonly string[]): Press;
  remove(input: string): Press;
  slide(name: string, rules?: Limits): Press;
  scrub(name: string, rules?: Limits): Press;
  action(name: string, data?: unknown): Named;
  again(): Press;
  step(name: string, values: readonly number[], by: 1 | -1, from?: number): Press;
  number(name: string, options: Field & Size): Slot;
  number(name: string, options?: Field): Part;
  vector(name: string, labels?: readonly string[], options?: Omit<Field, "from"> & { readonly from?: readonly number[]; readonly used?: number }): Part;
  readout(value: unknown, options: Field & Size & { readonly key?: string }): Slot;
  readout(value: unknown, options?: Field & { readonly key?: string }): Part;
  select(name: string, options?: Pane & Choices & { readonly groups?: readonly Choices[]; readonly from?: Literal; readonly action?: string; readonly pitch?: number }): Part;
  textLine(name: string, options?: Pane & { readonly hint?: string; readonly press?: Press }): Part;
  textEditor(name: string, options?: {
    readonly language?: "javascript" | "json" | "wgsl"; readonly help?: readonly (readonly [string, string])[]; readonly label?: string;
    readonly page?: { readonly sheet?: boolean; readonly shows?: readonly { readonly text: string; readonly blank?: "filled" | "open" }[]; readonly rows?: number; readonly size?: number; readonly width?: number; readonly monospace?: boolean; readonly wrap?: boolean; readonly footer?: boolean; readonly hint?: string };
  }): Part;
  ports(box: Box, ends: Ends): Box;
  ports(part: Part, ends: Ends): Part;
  row(parts: readonly Part[], options?: { readonly gap?: Gap; readonly align?: "start" | "center" | "end"; readonly justify?: "start" | "center" | "end" | "between" }): Part;
  column(parts: readonly Part[], options?: { readonly gap?: Gap; readonly align?: "start" | "center" | "end" }): Part;
}

type Metal = "steel" | "brass";
interface Figure { readonly key?: string; readonly x?: number; readonly y?: number; readonly width?: number; readonly size?: number; readonly color?: string; readonly digits?: number }
export interface Tools extends Size {
  readonly draw: Drawing;
  text(words: string | number, x: number, y: number, color?: string, size?: number, align?: Align, room?: number, bold?: boolean): void;
  note(words: string | Off, options?: { readonly x?: number; readonly y?: number; readonly room?: number; readonly color?: string }): void;
  number(value: number | null, options?: Figure & { readonly format?: Limits["format"]; readonly unit?: string; readonly label?: string; readonly align?: Align; readonly peers?: readonly number[] }): void;
  value(value: unknown, options: Figure & { readonly x: number; readonly y: number; readonly width: number; readonly height?: number; readonly shape?: Kind }): void;
  picture(picture: PictureSource, x: number, y: number, width: number, height: number, look?: { readonly align?: Align; readonly opacity?: number; readonly backed?: boolean }): void;
  swatch(color: Color, x: number, y: number, width: number, height: number, look?: { readonly opacity?: number; readonly shadow?: Shadow }): void;
  wave(shape: (at: number) => number, x: number, y: number, width: number, height: number, color: string, weight?: number): void;
  path(d: string, color: string, width?: number, fill?: string): void;
  line(x1: number, y1: number, x2: number, y2: number, color: string, width?: number): void;
  cross(x: number, y: number, color: string, r?: number): void;
  plus(x: number, y: number, color: string, r?: number): void;
  guide(d: string, color: string, weight?: number): void;
  trace(d: string, color: string, weight?: number): void;
  graticule(x1: number, y1: number, x2: number, y2: number, columns: number, rows: number): void;
  span(x1: number, y1: number, x2: number, y2: number, color: string, hole?: number): void;
  head(x: number, y: number, angle: number, color: string): void;
  ways(x: number, y: number, r: number, color: string): void;
  rail(x: number, y: number, width: number, height: number, share: number, at: number, colors?: readonly [string, string]): void;
  veil(options?: { readonly y?: number; readonly height?: number; readonly ground?: string }): void;
  lamp(value: unknown, x: number, y: number, radius?: number, color?: string): void;
  well(x: number, y: number, width: number, height: number, radius?: number): void;
  slip(x: number, y: number, width: number, height: number, radius?: number): void;
  opening(x: number, y: number, width: number, height: number, look?: { readonly radius?: number; readonly fill?: Paint }): void;
  lip(x: number, y: number, width: number, height: number, look?: { readonly ends?: number }): void;
  tape(x: number, y: number, width: number, height: number, look?: { readonly pitch?: number; readonly origin?: number; readonly locked?: boolean }): void;
  cast(lift: number): Shadow;
  rod(x1: number, y1: number, x2: number, y2: number, width: number, metal?: Metal): void;
  wire(d: string, width: number, metal?: Metal): void;
  disc(x: number, y: number, r: number, metal?: Metal, look?: { readonly shadow?: boolean }): void;
  screw(x: number, y: number, r?: number): void;
  driven(d: string): void;
  handle(x: number, y: number, width: number, height: number, radius: number, locked: boolean, color?: string): string;
  bead(x: number, y: number, r: number, locked: boolean, color?: string): string;
}
type Sheet = (p: Tools) => void;
type Sign = (p: Tools, x: number, y: number, color: string) => void;
export type Tone = readonly [from: string, to: string, edge: string, side: string, ink: string];
export type Key = readonly [
  press: Press | string | Off, label: string | Sign, locked?: boolean, look?: { readonly tone?: "white" | "gray" | "red" | "amber" | Tone; readonly down?: boolean; readonly joins?: number },
];

export interface Shade { readonly hue: number; readonly saturation: number; readonly value: number }
export interface Good extends Size { readonly value: unknown; readonly x: number; readonly y: number; readonly opacity?: number; readonly lift?: number }
type Grasp = Pick<Hand, "from" | "taken" | "settled">;
type Wired = { readonly [K in keyof Shade]?: boolean };
type Track = { readonly width?: number; readonly min?: number; readonly max?: number; readonly stops?: number | readonly number[] };
type Rail = { readonly width?: number; readonly off?: boolean; readonly wired?: boolean; readonly middle?: number };
type Whole<P> = P extends undefined ? never : P extends Port<infer T> ? T | null : unknown;
type Sampled<C, P, K> = K extends keyof P ? Whole<P[K]> : K extends keyof C ? C[K] : unknown;
export interface Instruments {
  readonly jack: number;
  readonly faderTravel: number;
  readonly squares: readonly number[];
  readonly ink: string;
  readonly legend: string;
  readonly ivory: string;
  readonly glass: string;
  readonly paper: string;
  readonly mint: string;
  readonly amber: string;
  readonly red: string;
  readonly low: string;
  readonly dim: string;
  readonly grid: string;
  readonly odd: string;
  readonly axisInk: readonly [string, string, string];
  readonly axisGlow: readonly [string, string, string];
  readonly smallDial: { readonly side: number; readonly rim: number; readonly disc: number };
  tint(color: string, share: number): string;
  sample<C, P, K extends keyof C | keyof P>(context: { readonly config: C; readonly ports: P }, name: K): Sampled<C, P, K>;
  sample(context: Face, name: string): unknown;
  samples<C, P, K extends keyof C | keyof P>(context: { readonly config: C; readonly ports: P }, names: readonly K[]): { readonly [N in K]: Sampled<C, P, N> };
  travel(name: string, target: number, ms?: number, state?: unknown): number;
  glow(name: string, on: boolean, color: string, blur: number, strength: number): { readonly shadow?: Shadow };
  face(width: number, height: number, paint: Sheet): Box;
  screen(height: number, paint: Sheet, width?: number): Slot;
  mount(slot: Slot, inputs: Table<number>, outputs?: Table<number>): Part;
  grip(place: Vector2, action?: string | Off, data?: unknown, size?: number | readonly [number, number]): Box;
  gauge(p: Tools, x: number, y: number, width: number, height: number, share: number, from?: number): void;
  encoder(context: Face, name: string, options?: Field & { readonly value?: number | null }): Part;
  fader(options: { readonly at?: number; readonly text?: string; readonly live?: boolean; readonly off?: boolean; readonly mark?: number; readonly meter?: (p: Tools, track: Required<Room> & { readonly w: number; readonly meter: number }) => void; readonly drag?: Press }): Slot;
  addInput(name: string): Part;
  crossKey(press: Press | Sets, width: number, height: number): Box;
  inlay(name: string, value: string | number | null, look: Pane & Limits & { readonly width: number; readonly height: number; readonly hint?: string }): Box;
  ledger(edits: { readonly binding: string; readonly action?: string }, width: number, height: number, look: { readonly strip: Vector4; readonly rules: readonly Vector4[]; readonly paint: Sheet }): Ledger;
  numberText(value: number | null, options?: { readonly format?: Limits["format"]; readonly unit?: string; readonly places?: number; readonly digits?: number }): string;
  clockText(seconds: number, places?: number, whole?: boolean): string;
  markText(n: number): string;
  key(key: Key, width: number, height: number): Box;
  keyBed(keys: readonly Key[], width: number, height: number): Box;
  springKeys(keys: readonly Key[], size?: Partial<Size>): Slot;
  ruling(chosen: number, need?: number): { readonly square: number; readonly squares: readonly number[] };
  zoomKeys(square: number, squares?: readonly number[]): readonly Key[];
  zoomBed(square: number, squares?: readonly number[]): Box;
  colorField(context: Face, name: string, options?: Partial<Size> & { readonly alpha?: boolean }): Slot;
  colorList(context: Face, name: string, options?: { readonly width?: number; readonly min?: number; readonly cover?: (color: Color | null) => Box | null }): Part;
  colorWheel(context: Face, name: string, options: { readonly color: Shade | null; readonly code: Color | null; readonly action: string; readonly type: string; readonly wired: Wired }): Box;
  colorDial(color: Shade | null, wired?: Wired, size?: Instruments["smallDial"]): Box;
  colorPicker(color: Color | null, drag: (part: string) => Press | Off, options?: { readonly alpha?: boolean; readonly code?: Box }): Slot;
  colorHex(color: unknown): string | null;
  readHex(text: string): Color;
  splitColor(color: Color): Shade;
  joinColor(shade: Shade): [number, number, number];
  moveColor(shade: Shade | null, event: Grasp, part: string, way?: number): Shade | null;
  turnedColor(color: Color | null, event: Grasp, part: string, size?: Instruments["smallDial"]): Color | null;
  slider(share: number, ground: (draw: Drawing, x: number, y: number, width: number, height: number) => void, options?: Rail): Box;
  opacityFace(color: Color, options?: Rail): Box;
  slid(event: Grasp, value: number, options?: Track): number | null;
  picturePanel(picture: PictureSource | null, options?: Partial<Size> & {
    readonly sized?: boolean; readonly foot?: number; readonly note?: string; readonly fault?: string | null; readonly frame?: { readonly box: Vector4 } | null;
    readonly under?: Sheet; readonly paint?: Sheet; readonly grips?: readonly Box[];
  }): Slot;
  complain(p: Tools, words: string, width?: number, height?: number, x?: number): void;
  faultOf(picture?: PictureSource | null): string | null;
  attempt<T>(make: () => T): T | { readonly fault: string };
  extent(picture: PictureSource, gray?: boolean): string;
  extent(picture: PictureSource | null, gray?: boolean): string | null;
  recordKey(p: Tools, x: number, y: number, on: boolean, down: boolean): void;
  recordSpot(x: number, y: number): Box;
  reelFoot(p: Tools, reel: { readonly width: number; readonly base: number; readonly seconds?: number; readonly at: number | null }): void;
  piano(width: number, keys: ReadonlySet<number>, look?: { readonly ink?: string; readonly play?: Press | Off; readonly idle?: boolean }): Slot;
  keyAt(x: number, y: number, width: number): number;
  noteName(key: number): string;
  caption(value: unknown, look?: { readonly digits?: number; readonly bare?: boolean; readonly letters?: number; readonly whole?: number; readonly shape?: Kind }): string;
  legible(text: string): string;
  measure(text: string): number;
  chipWidth(list: readonly unknown[] | null | undefined, kind: Kind): number;
  ripple(sound: Pick<Sound, "voice">): (at: number) => number;
  tray(width: number, height: number, goods: readonly Good[], kind: Kind, back: Sheet, front?: Sheet): Box;
}
interface Ledger {
  readonly whole: Box;
  put(box: Box, x: number, y: number, width: number, height: number): Box;
  cell(place: Vector4, text: string, edit: Edit, look?: { readonly color?: string; readonly size?: number; readonly side?: "Center" | "Right"; readonly format?: Limits["format"] }): Box;
  name(place: Vector4, name: string, title: string, edit: Edit, look?: object): Box;
  key(place: Vector4, press: Press): Box;
}
