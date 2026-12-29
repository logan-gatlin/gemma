import { array, color, boolean, choice, mesh, number, rgba, optional, points, string, struct, texture, transform, transforms, union, vector, type Gappy, type Transform, type ValueOf, type Vector2 } from "@gemma/core";
import { clamp, memo, spaces, literal } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { boundedColor } from "@gemma/graphics/stops.ts";
import { namedDots } from "./dots.ts";
import { isTable, named, placesOf, spots, type Listed, type Places } from "./places.ts";
import { clearSky } from "./sky.ts";
import { cameraShape } from "./view.ts";

export type Light = ValueOf<typeof lightShape>;
export type Shader = Gappy<ValueOf<typeof shaderShape>>;
export type Force = Gappy<ValueOf<typeof forceShape>>;
export type Lines = ValueOf<typeof linesShape>;
export type Material = Gappy<ValueOf<typeof materialShape>>;
export type Thing = Gappy<ValueOf<typeof objectShape>>;
type Things = Gappy<ValueOf<typeof thingsShape>>;
export type Item = Gappy<ValueOf<typeof things>> extends readonly (infer Each)[] ? Each : never;
export type Scene = Gappy<ValueOf<typeof sceneShape>>;
const lightShape = struct({
  color: color(), intensity: number(), toward: optional(vector(3)),
  position: optional(vector(3)), cone: number(), size: number(), shadows: boolean(), detail: number(), corners: boolean(), image: optional(texture()),
}, "light");
export const light = () => lightShape;
export const lights = {
  from({ color = rgba(1, 1, 1), intensity = 1, cone = 360, size = 0, shadows = false, detail = 1, corners = true, ...rest }: Partial<Light> = {}): Light {
    return { ...rest, color: boundedColor(color), intensity, cone, size, shadows, detail, corners };
  },
};
export const isAmbient = (light: Light) => !light.toward;
export const intensityOf = (color: Light["color"], intensity: number) => intensity * clamp(color[3]);
export const lightFrom = (rotation: number, tilt: number) => transforms.from({ rotation: [-tilt, rotation, 0] }).z;
export const sky = (intensity: number) => lights.from({ intensity, image: clearSky() });
const sun = lights.from({ toward: lightFrom(-20, 50), intensity: 0.85, size: 3, shadows: true });
export const daylight = (): readonly Light[] => [sun, sky(0.35)];
const written = {
  numbers: array(number()), images: array(struct({ picture: optional(texture()) })), lists: array(struct({ numbers: array(number()) })),
};
export const shaderShape = struct({ source: string(), ...written }, "surface shader"), forceShape = struct({ push: string(), ...written }, "force");
export const standard = Object.freeze({
  source: `fn shade(s: Surface) -> vec3f {
  return s.lit;
}`, numbers: [0, 0, 0, 0], images: [], lists: [],
});

export const linksShape = points({ from: number(), to: number(), opacity: optional(number()) }, "link"), linesShape = struct({ points: spots, links: linksShape, width: number() }, "lines");
export const geometry = mesh({ position: vector(3), normal: vector(3) });
export const placement = union(transform(3), transform(2));
export const alphas = ["Cutout", "Blend", "Shadow"] as const;
export const materialShape = struct({
  tint: color(), image: optional(texture()), shader: optional(shaderShape), alpha: choice(...alphas),
  roughness: union(number(), texture()), metal: union(number(), texture()),
  normalMap: optional(texture()), heightMap: optional(texture()), height: number(), repeat: optional(vector(2)),
}, "material");
export const material = () => materialShape;
type Look = Omit<Partial<Material>, "repeat"> & { readonly repeat?: number | Vector2 };
export const materials = {
  from({ tint = rgba(1, 1, 1), alpha = "Cutout", roughness = 1, metal = 0, height = 10, repeat, ...rest }: Look = {}): Material {
    return { ...rest, tint: boundedColor(tint), alpha, roughness, metal, height, ...repeat !== undefined && { repeat: typeof repeat === "number" ? [repeat, repeat] : repeat } };
  },
};
export const objectShape = struct({
  geometry: union(geometry, points(named, "place"), linesShape), placement, material: optional(material()),
}, "object");

export const object = () => objectShape;
export const objects = {
  from<T extends { readonly geometry: unknown; readonly placement?: Transform }>(given: T): Omit<T, "placement"> & { readonly placement: Transform } {
    const { placement = spaces.identity(3), ...rest } = given;
    return { ...rest, placement };
  },
};
const things = array(union(object(), geometry, linesShape));
export const thingsShape = union(things, spots);
export const sceneShape = struct({ camera: cameraShape, objects: array(union(objectShape, geometry, linesShape, literal(null))), depthMap: texture(), objectMap: texture() }, "scene");

type List = readonly Item[];
export type Wired = readonly (Things | null | undefined)[];
const none: List = Object.freeze([]), missing: List = Object.freeze([null]), alone = memo((dots: Listed): List => Object.freeze([objects.from({ geometry: namedDots(dots) })]));
const joined = memo((first: List) => memo((second: List): List => Object.freeze([...first, ...second])));
const listOf = (given: Things | null | undefined) => {
  if (!given) return missing;
  if (isTable(given)) return alone(given);
  const first = given.find(item => item !== null);
  return first && !about(first) && "position" in first && Array.isArray(first.position) && first.position.length === 3 ? alone(placesOf(given as Places)) : given;
};
export const thingsOf = (rows: Wired) => rows.length ? rows.map(listOf).reduce((all, row) => joined(all)(row)) : none;
export const sizesOf = (rows: Wired) => rows.map(row => listOf(row).length);
export function placeIn(sizes: readonly number[], index: number): Vector2 {
  let row = 0;
  while (index >= sizes[row]) index -= sizes[row++];
  return [row, index];
}
export const calledIn = (rows: Wired, first: number) => (index: number) => {
  const sizes = sizesOf(rows), [row, item] = placeIn(sizes, index), name = rows.length > 1 ? "Object " + (row + first) : "Object";
  return sizes[row] > 1 ? "Item " + item + " of " + name : name;
};
