import { struct, texture } from "@gemma/core";
import { frameShape } from "./shapes.js";

export const poses = new WeakMap();
export const historyShape = struct({
  previous: frameShape, motion: texture(),
}, "past frame");
