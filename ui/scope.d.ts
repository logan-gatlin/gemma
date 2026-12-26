import type * as gemma from "../libraries/core/index.ts";
import type * as internal from "../libraries/core/internal.ts";

declare global {
  type Box = gemma.Box;
  type Color = gemma.Color;
  type Choices = gemma.Choices;
  type Edit = gemma.Edit;
  type Ends = gemma.Ends;
  type Face = gemma.Face;
  type Field = gemma.Field;
  type Frame = gemma.Frame;
  type Good = gemma.Good;
  type Instruments = gemma.Instruments;
  type Hand = gemma.Hand;
  type Key = gemma.Key;
  type Kind = gemma.Kind;
  type Length = gemma.Length;
  type Limits = gemma.Limits;
  type Literal = gemma.Literal;
  type Look = gemma.Look;
  type Numbers = gemma.Numbers;
  type Off = gemma.Off;
  type Outlet = gemma.Outlet;
  type Paint = gemma.Paint;
  type Pane = gemma.Pane;
  type Paper = gemma.Drawing;
  type Part = gemma.Part;
  type Path = gemma.Path;
  type Picture = gemma.Picture;
  type Port = gemma.Port;
  type Press = gemma.Press;
  type Room = gemma.Room;
  type Shade = gemma.Shade;
  type Shadow = gemma.Shadow;
  type Size = gemma.Size;
  type Slot = gemma.Slot;
  type Sound = gemma.Sound;
  type Surfaces = gemma.Surfaces;
  type Table<T> = gemma.Table<T>;
  type Tone = gemma.Tone;
  type Tools = gemma.Tools;
  type Vector2 = gemma.Vector2;
  type Vector3 = gemma.Vector3;
  type Vector4 = gemma.Vector4;
  type View = gemma.View;
  type Widgets = gemma.Widgets;

  interface Print { readonly number?: number }
  interface Media {
    view(picture: Picture): Size & { readonly format: gemma.Format | "bgra8"; readonly print: Print } | null;
    glance(picture: Picture, format: string): gemma.Glance<gemma.Format> | null;
    shrink(size: Size & { readonly format: gemma.Format }, data: ArrayLike<number>, columns: number, rows: number): { readonly data: ArrayLike<number> };
    print(bytes: ArrayLike<number>): Print;
    mediaError(picture: Picture): string | null;
    nodeError(): string | null;
    nodeWaits(): string | null;
    kindOf(key: string): Kind | undefined;
    plural: typeof internal.plural;
    readonly fileFilters: typeof internal.fileFilters;
    readonly light: typeof internal.light;
  }

  interface Travel { from: number; to: number; readonly state: unknown; readonly start: number; ms: number }
  interface Steady { readonly value: number; readonly places: number; readonly until: number; readonly unit: string; readonly size: number }
  interface Motion {
    readonly now: number;
    readonly still?: boolean;
    moving?: boolean;
    until?: number;
    asked?: Map<string, number>;
    tracks?: Map<string, Travel | Steady>;
  }
  const currentMotion: () => Motion | undefined;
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
