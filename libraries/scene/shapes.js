import { array, boolean, choice, literal, memo, mesh, number, optional, points, string, struct, texture, transform, transforms, union, vector } from "@gemma/core";
import { namedDots } from "./dots.js";
import { named, spots } from "./places.js";
import { cameraShape } from "./view.js";

export const lightShape = struct({
  color: vector(3), intensity: number(), toward: optional(vector(3)),
  position: optional(vector(3)), cone: optional(number()), size: optional(number()), shadows: optional(boolean()), detail: optional(number()), corners: optional(boolean()), image: optional(texture()),
}, "light");
export const isAmbient = light => !light.toward;
export const lightFrom = (rotation, tilt) => transforms.from({ rotation: [-tilt, rotation, 0] }).z;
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
export const alphas = ["Cutout", "Blend", "Shadow"];
export const materialShape = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape),
  roughness: optional(number()), metal: optional(number()), alpha: optional(choice(...alphas)), repeat: optional(boolean()),
}, "material");
export const objectShape = struct({
  geometry: union(geometry, points(named, "place"), linesShape), placement: optional(placement), material: optional(materialShape),
}, "object");

const things = array(union(objectShape, geometry, linesShape, literal(null)));
export const thingsShape = union(things, spots);
export const sceneShape = struct({ camera: cameraShape, objects: things, depthMap: texture(), objectMap: texture() }, "scene");

const none = Object.freeze([]), missing = Object.freeze([null]), alone = memo(dots => Object.freeze([{ geometry: namedDots(dots) }]));
const joined = memo(first => memo(second => Object.freeze([...first, ...second])));
const listOf = given => !given ? missing : given.points ? alone(given) : given;
export const thingsOf = rows => rows.length ? rows.map(listOf).reduce((all, row) => joined(all)(row)) : none;
export const sizesOf = rows => rows.map(row => listOf(row).length);
export function placeIn(sizes, index) {
  let row = 0;
  while (index >= sizes[row]) index -= sizes[row++];
  return [row, index];
}
export const calledIn = (rows, first) => index => {
  const sizes = sizesOf(rows), [row, item] = placeIn(sizes, index), name = rows.length > 1 ? "Object " + (row + first) : "Object";
  return sizes[row] > 1 ? "Item " + item + " of " + name : name;
};
