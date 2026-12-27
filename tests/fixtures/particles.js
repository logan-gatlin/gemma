import { array, boolean, number, optional, struct, union, vector } from "@gemma/core";
import { literal } from "@gemma/core/internal.ts";

function particle(dimensions) {
  return struct({
    position: vector(dimensions),
    velocity: vector(dimensions),
    mass: number(),
    active: boolean(),
    tag: optional(array(union(literal("A"), literal("hot"), literal("cold")), 2)),
  });
}

const Particle = particle(3);

export default {
  name: "Particles",
  outputs: { particles: array(Particle, 2) },
  execute: () => ({
    particles: [
      { position: [0, 1, 0], velocity: [1, 0, 0], mass: 2, active: true, tag: ["A", "hot"] },
      { position: [1, 2, 3], velocity: [0, 1, 0], mass: 5, active: false },
    ],
  }),
};
