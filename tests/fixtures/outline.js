import { transforms } from "@gemma/core";

export default class {
  static meta = { name: "Outline" };
  path = [[0, 0], [1, 0], [1, 1]];
  static test = 'fields path:vector2[]; in transform:@scene/transform.transform|@scene/transform-3d.transform path; out path:vector3[]';
  execute([{ transform, path }]) {
    return [{ path: path.map(([x, y]) => transforms.join(transform, transforms.from({ position: [x, y, 0] })).origin) }];
  }
}
