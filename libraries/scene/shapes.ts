import { array, boolean, choice, literal, mesh, number, optional, points, string, struct, texture, transform, transforms, union, vector, type Gappy, type ValueOf, type Vector2 } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { namedDots } from "./dots.ts";
import { named, spots, type Listed } from "./places.ts";
import { cameraShape } from "./view.ts";

export type Light = ValueOf<typeof lightShape>;
export type Shader = Gappy<ValueOf<typeof shaderShape>>;
export type Force = Gappy<ValueOf<typeof forceShape>>;
export type Lines = ValueOf<typeof linesShape>;
export type Material = Gappy<ValueOf<typeof materialShape>>;
export type Thing = Gappy<ValueOf<typeof objectShape>>;
export type Things = Gappy<ValueOf<typeof thingsShape>>;
export type Item = Gappy<ValueOf<typeof things>> extends readonly (infer Each)[] ? Each : never;
export type Scene = Gappy<ValueOf<typeof sceneShape>>;
export const lightShape = struct({
  color: vector(3), intensity: number(), toward: optional(vector(3)),
  position: optional(vector(3)), cone: optional(number()), size: optional(number()), shadows: optional(boolean()), detail: optional(number()), corners: optional(boolean()), image: optional(texture()),
}, "light");
export const isAmbient = (light: Light) => !light.toward;
export const lightFrom = (rotation: number, tilt: number) => transforms.from({ rotation: [-tilt, rotation, 0] }).z;
const written = {
  numbers: array(number()), images: array(struct({ picture: optional(texture()) })), lists: array(struct({ numbers: array(number()) })),
};
export const shaderShape = struct({ source: string(), ...written }, "surface shader"), forceShape = struct({ push: string(), ...written }, "force");
export const standard = Object.freeze({
  source: `fn shade(s: Surface) -> vec3f {
  return s.lit;
}`, numbers: [0, 0, 0, 0], images: [], lists: [],
});

export const linesShape = struct({ points: spots, links: points({ from: number(), to: number(), opacity: optional(number()) }, "link"), width: number() }, "lines");
export const geometry = mesh({ position: vector(3), normal: vector(3) });
export const placement = union(transform(3), transform(2));
export const alphas = ["Cutout", "Blend", "Shadow"] as const;
export const materialShape = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape), alpha: optional(choice(...alphas)),
  roughness: optional(union(number(), texture())), metal: optional(union(number(), texture())),
  normalMap: optional(texture()), heightMap: optional(texture()), height: optional(number()), repeat: optional(vector(2)),
}, "material");
export const objectShape = struct({
  geometry: union(geometry, points(named, "place"), linesShape), placement: optional(placement), material: optional(materialShape),
}, "object");

const things = array(union(objectShape, geometry, linesShape));
export const thingsShape = union(things, spots);
export const sceneShape = struct({ camera: cameraShape, objects: array(union(objectShape, geometry, linesShape, literal(null))), depthMap: texture(), objectMap: texture() }, "scene");

type List = readonly Item[];
export type Wired = readonly (Things | null | undefined)[];
const none: List = Object.freeze([]), missing: List = Object.freeze([null]), alone = memo((dots: Listed): List => Object.freeze([{ geometry: namedDots(dots) }]));
const joined = memo((first: List) => memo((second: List): List => Object.freeze([...first, ...second])));
const listOf = (given: Things | null | undefined) => !given ? missing : "points" in given ? alone(given) : given;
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
