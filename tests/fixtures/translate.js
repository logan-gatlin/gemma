export default class {
  static meta = { name: "Translate" };
  offset = [1, 0, 0];
  static test = 'vars T:record(position:vector3)[]; fields offset:vector3; in offset points:T; out translated:T';
  execute([{ points, offset }]) {
    if (points === null) return [{ translated: null }];
    const translated = points.map(point => ({
      ...point,
      position: point.position.map((x, i) => x + offset[i]),
    }));
    return [{ translated }];
  }
}
