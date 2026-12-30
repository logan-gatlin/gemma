import type { Box, Color, Handler, Kind, Off, Sets, Toward, Vector2, Vector4, Writing as TextOptions } from "@gemma/core";

export type Tint = string | Color | readonly [from: string | Color, to: string | Color, angle?: number];
export interface Writing extends TextOptions {
  readonly label?: string; readonly unit?: string; readonly min?: number; readonly max?: number; readonly step?: number; readonly span?: Vector2;
  readonly names?: readonly string[];
}
export interface Look extends Writing {
  readonly fill?: Tint; readonly stroke?: Tint; readonly width?: number; readonly radius?: number; readonly opacity?: number; readonly lift?: number; readonly glow?: number;
  readonly color?: Tint; readonly size?: number; readonly align?: "start" | "center" | "end"; readonly font?: "code"; readonly type?: Kind | string; readonly id?: string;
  readonly onPress?: Handler | Sets | false; readonly onDrag?: Handler | Sets | Off; readonly onRightPress?: Handler | Sets | Off; readonly cursor?: Parameters<Box["cursor"]>[0];
}
export interface Place { readonly box: Vector4; readonly scale: number; at(point: Vector2): Vector2; from(place: Vector2): Vector2 }
export interface Pen {
  rect(x: number, y: number, width: number, height: number, look?: Look | Tint, inside?: () => void): void;
  circle(x: number, y: number, radius: number, look?: Look | Tint, inside?: () => void): void;
  path(way: string | readonly Vector2[], look?: Look | Tint): void;
  show(value: unknown, x: number, y: number, width?: number, height?: number, look?: Look | Tint): Place;
}
type Part = Box | null | false | undefined;
interface Kit {
  plate(...parts: readonly Part[]): Box;
  column(...parts: readonly Part[]): Box;
  row(...parts: readonly Part[]): Box;
  title(): Box;
  icon(): Box;
  ring(name: string, toward?: Toward): Box;
  field(name: string, options?: Writing): Box;
  canvas(width: number, height: number, paint: ((p: Pen) => Generator<void, void>) | ((p: Pen) => void)): Box;
  screen(value: unknown, size?: { readonly width?: number; readonly height?: number }): Box;
  readout(value: unknown, look?: Look): Box;
  knob(name: string): Box;
  fader(name: string): Box;
  wheel(name: string): Box;
  piano(width: number, held: Iterable<number>): Box;
  moved(from: number, pixels: number, unit: number, limits?: { readonly min?: number; readonly max?: number; readonly stops?: number | readonly number[] }): number;
  travel(name: string, target: number, ms?: number): number;
  steady<T>(value: T, fits?: (former: T) => boolean): T;
  words(value: unknown, unit?: string): string;
  roundUp(number: number): number;
}
export type { Color, Kit };

type Name = keyof Kit;
const part = <K extends Name>(name: K) => ((...given: Parameters<Kit[K]>) => Reflect.get(Reflect.get(Reflect.get(globalThis, Symbol.for("gemma.ui")), "kit"), name)(...given)) as Kit[K];

export const plate = part("plate"), column = part("column"), row = part("row"), title = part("title"), icon = part("icon"), ring = part("ring");
export const field = part("field"), canvas = part("canvas"), screen = part("screen"), readout = part("readout"), knob = part("knob"), fader = part("fader"), wheel = part("wheel"), piano = part("piano");
export const moved = part("moved"), travel = part("travel"), steady = part("steady"), words = part("words"), roundUp = part("roundUp");
