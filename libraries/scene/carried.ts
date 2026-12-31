import { transforms, type Color, type Transform, type Vector3 } from "@gemma/core";
import { spaces, vectors } from "@gemma/core/internal.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { anglesOf, bounded, placeOf, type Place } from "./places.ts";

export type Carried = {
  readonly position: Vector3;
  readonly rotation: Vector3;
  readonly scale: Vector3;
  readonly color?: Color;
  readonly opacity?: number;
};

export function carried(place: Place, by: Transform): Carried {
  const { position, rotation, scale } = placeOf(place);
  const parent = spaces.solid(by), axes = [parent.x, parent.y, parent.z];
  const { cross, dot, times } = vectors;
  const facing = three(k => axes[k][k] / (Math.hypot(...axes[k]) || 1));
  const back = dot(parent.x, cross(parent.y, parent.z)) < 0 ? facing.indexOf(Math.min(...facing)) : -1;
  const frame = transforms.join(parent, transforms.from({ rotation }));
  const basis = [frame.x, frame.y, frame.z], [x, y, z] = basis.map((v, k) => k === back ? times(v, -1) : v);
  const turn = spaces.rotation<3>({ x, y, z, origin: frame.origin });
  const angles: [number, number, number] = [0, 0, 0];
  anglesOf([...turn.x, ...turn.y, ...turn.z], angles, 0);
  const size = three(k => scale[k] * dot(basis[k], [turn.x, turn.y, turn.z][k]));
  return bounded({ ...place, position: spaces.point(parent, position), rotation: angles, scale: size });
}
