import { expect, test } from "bun:test";
import { any, array, number, union, vector, type Kind } from "@gemma/core";
import { mapped, resultOf, type Positions } from "../libraries/graphics/floor.ts";
import { projection, type Points } from "../libraries/graphics/quad.ts";

test("Survey marks on a tilted floor stay on the plan, including a fifth mark and the horizon", () => {
  const camera: Points = [[-200, 90], [200, 90], [400, -90], [-400, -90]];
  const plan: Points = [[-300, 120], [300, 120], [300, -120], [-300, -120]];
  const check = (target: Points) => {
    const project = projection(camera, target);
    camera.forEach((p, i) => target[i].forEach((n, j) => expect(project(p)?.[j]).toBeCloseTo(n, 8)));
    return project;
  };
  const map = check(plan);
  expect(map([160, -18])?.[0]).toBeCloseTo(150, 8);
  expect(map([160, -18])?.[1]).toBeCloseTo(-60, 8);
  expect(map([20, 269])?.[1]).toBeGreaterThan(120);
  expect(map([20, 270])).toBeNull();
  expect(map([20, 270.00001])).toBeNull();
  expect(map([20, 300])).toBeNull();
  const point = vector(2, { unit: "px" }), list = array(point, 3);
  const mark = [160, -18] as const, marks = [mark, null, [20, 300]] as const;
  function checkShape(kind: Kind, position: Positions, output: Kind, result: unknown) {
    expect(resultOf(kind)).toEqual(output);
    expect(mapped(map, position, kind)).toEqual(result);
  }
  checkShape(array(number(), 2), mark, point, map(mark));
  checkShape(array(number(), 2), [null, null], point, null);
  checkShape(list, marks, list, [map(mark), null, null]);
  checkShape(any(), marks, union(point, array(point)), [map(mark), null, null]);
  checkShape(union(point, list), marks, union(point, list), [map(mark), null, null]);
  checkShape(union(point, list), mark, union(point, list), map(mark));
  const moved = check(plan.with(1, [170, 150]));
  const back = projection(plan.with(1, [170, 150]), camera);
  for (const p of [[160, -18], [-100, 32], [0, 0]] as const) {
    expect(moved(p)).not.toEqual(map(p));
    const result = back(moved(p)!);
    p.forEach((n, i) => expect(result?.[i]).toBeCloseTo(n, 8));
  }
  for (const bad of [plan.with(1, plan[0]), plan.with(1, [-200, -90]), plan.with(1, plan[2]).with(2, plan[1])]) {
    expect(() => projection(bad, plan)).toThrow();
    expect(() => projection(camera, bad)).toThrow();
  }
});
