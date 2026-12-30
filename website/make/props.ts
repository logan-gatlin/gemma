import type { Color, Range, Vector2 } from "@gemma/core";

interface Row {
  speed: Range<0, 20> | null;
  size: number | null;
  place: Vector2 | null;
  ink: Color | null;
  name: string | null;
  way: string | null;
  level: Range<0, 1> | null;
  width: number | null;
  height: number | null;
}

export default class Props {
  speed: Range<0, 20> = 12.5;
  size = 18;
  place: Vector2 = [3, 4];
  ink: Color = [1, 0.55, 0.2, 1];
  name = "Ada";
  way = "Ride";
  level: Range<0, 1> = 0.5;
  width = 12;
  height = 5;
  execute(given: Row[]) {
    return given.map(({ width, height }) => ({ area: width == null || height == null ? null : width * height }));
  }
}
