import type * as gemma from "../libraries/core/index.ts";
import type * as internal from "../libraries/core/internal.ts";
import type * as engine from "../src/types.ts";
import type * as parts from "../libraries/ui/index.ts";

declare global {
  type Box = gemma.Box;
  type Color = gemma.Color;
  type Edit = gemma.Edit;
  type Ends = gemma.Ends;
  type Frame = gemma.Frame;
  type Kind = gemma.Kind;
  type Kit = parts.Kit;
  type Laid = parts.Place;
  type Length = gemma.Length;
  type Limits = gemma.Limits;
  type Literal = gemma.Literal;
  type Look = gemma.Look;
  type Numbers = gemma.Numbers;
  type Off = gemma.Off;
  type Paint = gemma.Paint;
  type Paper = gemma.Drawing;
  type Mesh = gemma.Mesh;
  type Align = gemma.Align;
  type Pen = parts.Pen;
  type PenLook = parts.Look & { readonly hitRadius?: number; readonly hitCenter?: Vector2 };
  type Tint = parts.Tint;
  type Writing = parts.Writing;
  type Given = Box | null | false | undefined;
  type Shape = gemma.Shape;
  type Path = gemma.Path;
  type Picture = gemma.Picture;
  type PictureSource = gemma.PictureSource;
  type Press = gemma.Press;
  type Room = gemma.Room;
  type Sets = gemma.Handler | gemma.Sets;
  type Shade = gemma.Shade;
  type Shadow = gemma.Shadow;
  type Size = gemma.Size;
  type Sound = gemma.Sound;
  type Surfaces = gemma.Surfaces;
  type Toward = gemma.Toward;
  type Table<T> = gemma.Table<T>;
  type Vector2 = gemma.Vector2;
  type Vector3 = gemma.Vector3;
  type Vector4 = gemma.Vector4;
  type View = gemma.View;

  interface Print { readonly number?: number }
  interface Media {
    mediaIn(value: unknown, deep?: boolean): "texture" | "mesh" | "points" | "sound" | undefined;
    forDisplay(value: PictureSource): Picture;
    model(mesh: Mesh): Picture | undefined;
    about(picture: Picture): { readonly texture: { readonly format: gemma.Format } };
    view(picture: PictureSource): Size & { readonly video?: boolean; readonly format: gemma.Format | "bgra8"; readonly print: Print } | null;
    glance(picture: Picture): gemma.Glance | null;
    pixelsAs<F extends gemma.Format>(given: gemma.Glance, format: F): gemma.Samples[F];
    shrink(size: Size & { readonly format: gemma.Format }, data: ArrayLike<number>, columns: number, rows: number): { readonly data: ArrayLike<number> };
    print(bytes: ArrayLike<number>): Print;
    mediaError(picture: PictureSource): string | null;
    nodeError(): string | null;
    nodeWaits(): string | null;
    kindOf(key: string): Kind | undefined;
    sketch(drawing: unknown): Size & { readonly middle: Vector2; lightness(): number; markup(sheet: Size & { readonly scale: number; readonly center: Vector2; readonly id: string }): string };
    plural: typeof internal.plural;
    readonly picker: engine.Schemes["picker"];
    readonly entered: engine.Schemes["entered"];
    readonly printed: engine.Schemes["printed"];
    readonly fileFilters: typeof internal.fileFilters;
    readonly light: typeof internal.light;
  }

  interface Travel { from: number; to: number; readonly state: unknown; readonly start: number; ms: number }
  interface Steady { readonly value: number; readonly places: number; readonly until: number; readonly unit: string; readonly size: number }
  interface Stay { readonly over: boolean; readonly until?: number }
  interface InkTrace { readonly values: { at: number; y: number }[] }
  interface Motion {
    readonly now: number;
    readonly still?: boolean;
    moving?: boolean;
    until?: number;
    asked?: Map<string, number>;
    tracks?: Map<string, Travel | Steady | Stay | InkTrace>;
  }
  interface Card {
    readonly slots?: Table<{ readonly rack: boolean; readonly items: readonly { readonly node: string }[] }>;
    readonly guest?: boolean;
    readonly canvases?: Generator<void, void>[];
    prepare(paint: () => boolean): boolean;
    readonly inputs: Table<"required" | "override" | "optional">;
    readonly refused: Table<Refused>;
    readonly stray: readonly string[];
    readonly gone: readonly string[];
    readonly vacant: readonly string[];
    readonly groups: readonly string[];
    readonly outputs: readonly string[];
    sizeOutputs?(): void;
    place(): { readonly at: number; readonly room?: Size };
    still<T extends object>(data: T): T;
    readonly at: string;
    count: number;
    readonly context: {
      readonly config: Table<unknown>; readonly busy: boolean;
      readonly windows: { readonly monitors: readonly gemma.Monitor[]; readonly open: string | null };
      keep<T>(value: T, fits: (former: T) => boolean): T;
      open(name: string, build: () => { readonly root: object }): Press;
    };
    readonly serial: number;
    readonly hands: Map<string, Sets>;
    wish?: { readonly port: string; make(): object };
    wired(name: string): boolean;
    readonly hidden: readonly Map<string, boolean>[];
    connected(name: string, input: boolean): boolean;
    held(name: string): boolean;
    known(name: string): boolean;
    value(name: string, output?: boolean, control?: boolean): unknown;
    refresh?: (face: Data, read: (key: string, output: boolean) => number, changes: { values?: string[] }) => Data;
    kind(name: string, output?: boolean): Kind | undefined;
    label(name: string, output?: boolean): string;
    group(name: string): { readonly members: readonly string[]; readonly min?: number; readonly shape: Kind };
    readonly defaults: readonly string[];
    readonly args: readonly string[];
    readonly shown: Set<string>;
    readonly ends: Map<string, { anchors?: Ends[] } | null>;
    kindOf(value: unknown): Kind | undefined;
  }
  const current: () => { readonly keyboard: typeof internal.keyboard; readonly shades: typeof internal.shades; readonly motion?: Motion; readonly card?: Card; readonly hand?: { readonly fine?: number; readonly zoom?: number } };
  const host: {
    readonly fieldSize: Size;
    readonly spacing: Table<number> & { readonly joined: number; readonly normal: number; readonly section: number };
    readonly corners: { readonly display: number; readonly control: number; readonly detail: number };
    readonly checks: readonly [string, string];
    readonly jack: number;
    readonly ink: string;
    readonly legend: string;
    readonly ivory: string;
    readonly glass: string;
    readonly mint: string;
    readonly amber: string;
    readonly red: string;
  };
}
