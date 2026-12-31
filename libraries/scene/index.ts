import type { Vector2, Vector3 } from "@gemma/core";
import * as view from "./view.ts";

export { cameras } from "./view.ts";
export { lights, materials, objects, type Force, type Light, type Lines, type Material, type Shader, type Thing } from "./shapes.ts";
export type { Place } from "./places.ts";
export type Camera = view.Camera;
export const project = (camera: Camera, point: Vector3) => view.project(view.viewOf(camera), point);
export const unproject = (camera: Camera, at: Vector2, depth: number) => view.unproject(view.viewOf(camera), at, depth);
