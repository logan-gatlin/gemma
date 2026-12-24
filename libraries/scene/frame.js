import { struct, texture } from "@gemma/core";
import { frameShape } from "./material.js";

export const poses = new WeakMap();
export const historyShape = struct({
  previous: frameShape, motion: texture({ format: "rgba16f" }),
}, "past frame");
