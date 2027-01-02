const modelled = (() => {
  const { abs, ceil, cos, floor, hypot, max, min, sin } = Math, most = 60000, turn = 0.6, tilt = 0.45, light = [-0.42, 0.66, 0.62];
  const known = new WeakMap<Mesh, Map<string, Element>>();

  function turned(places: Float32Array) {
    const count = floor(places.length / 3), out = new Float32Array(3 * count), [c, s, d, t] = [cos(turn), sin(turn), cos(tilt), sin(tilt)], box = [Infinity, Infinity, -Infinity, -Infinity];
    for (let i = 0; i < 3 * count; i += 3) {
      const x = places[i] * c - places[i + 2] * s, deep = places[i] * s + places[i + 2] * c, y = places[i + 1] * d - deep * t;
      out[i] = x, out[i + 1] = y, out[i + 2] = places[i + 1] * t + deep * d;
      if (!Number.isFinite(x + y)) continue;
      box[0] = min(box[0], x), box[1] = min(box[1], y), box[2] = max(box[2], x), box[3] = max(box[3], y);
    }
    return { out, box, count };
  }

  function painted(mesh: Mesh, columns: number, rows: number) {
    const { out, box: [left, low, right, high], count } = turned(mesh.position), pixels = new Uint8Array(4 * columns * rows), depth = new Float32Array(columns * rows).fill(-Infinity);
    const scale = min((columns - 12) / (right - left), (rows - 12) / (high - low)), size = scale < Infinity ? scale : 1, step = 9 * max(1, ceil(count / 3 / most));
    const place = (i: number) => [columns / 2 + size * (out[i] - (left + right) / 2), rows / 2 - size * (out[i + 1] - (low + high) / 2), size * out[i + 2]];
    if (left <= right) for (let i = 0; i + 8 < out.length; i += step) {
      const [ax, ay, az] = place(i), [bx, by, bz] = place(i + 3), [cx, cy, cz] = place(i + 6), area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
      if (!area || !Number.isFinite(area + az + bz + cz)) continue;
      const n = [(by - ay) * (cz - az) - (bz - az) * (cy - ay), (bz - az) * (cx - ax) - (bx - ax) * (cz - az), area], long = hypot(...n) * (area < 0 ? -1 : 1);
      const shade = 0.34 + 0.66 * max(0, (n[0] * light[0] - n[1] * light[1] + n[2] * light[2]) / long), tint = [214, 225, 227].map(part => part * shade);
      const [top, bottom] = [max(0, floor(min(ay, by, cy))), min(rows - 1, ceil(max(ay, by, cy)))], [from, to] = [max(0, floor(min(ax, bx, cx))), min(columns - 1, ceil(max(ax, bx, cx)))], rim = -0.5 * (abs(bx - ax) + abs(cx - ax) + abs(cx - bx) + abs(by - ay) + abs(cy - ay) + abs(cy - by)) / abs(area) / 3;
      for (let y = top; y <= bottom; y++) for (let x = from; x <= to; x++) {
        const b = ((x + 0.5 - ax) * (cy - ay) - (y + 0.5 - ay) * (cx - ax)) / area, c = ((bx - ax) * (y + 0.5 - ay) - (by - ay) * (x + 0.5 - ax)) / area, a = 1 - b - c;
        if (a < rim || b < rim || c < rim) continue;
        const deep = a * az + b * bz + c * cz, at = y * columns + x;
        if (deep <= depth[at]) continue;
        depth[at] = deep, pixels[4 * at] = tint[0], pixels[4 * at + 1] = tint[1], pixels[4 * at + 2] = tint[2], pixels[4 * at + 3] = 255;
      }
    }
    return pixels;
  }

  return (mesh: Mesh, width: number, height: number) => {
    let views = known.get(mesh);
    if (!views) known.set(mesh, views = new Map());
    const size = width + " " + height, old = views.get(size);
    if (old) return old;
    const [columns, rows] = [width, height].map(n => max(1, Math.round(2 * n)));
    const made = new Element({ image: { width: max(1, Math.round(width)), height: max(1, Math.round(height)), columns, rows, pixels: media().print(painted(mesh, columns, rows)) } });
    if (views.size === 4) views.delete(views.keys().next().value!);
    views.set(size, made);
    return made;
  };
})();
