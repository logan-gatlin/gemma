import type { Color, Range, Vector2 } from "@gemma/core";

interface Row {
  speed: Range<0, 20>;
  size: number;
  place: Vector2;
  ink: Color;
  name: string;
  way: string;
  level: Range<0, 1>;
  width: number;
  height: number;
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
  execute({ width, height }: Row) {
    return { area: width * height };
  }
}
