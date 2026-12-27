interface Whole { readonly root: Data; readonly face?: Data }
interface Named { readonly key: string; name?: string; readonly sets: readonly string[] }
interface Crop { readonly full: Vector4; readonly rounds: readonly (readonly [number, number, number, number, number])[] }
type Layers = readonly [number, Vector4, Crop | null][];
function pieces({ root, face }: Whole, layers: readonly Layers[] = []) {
  const { outputs, groups, hands, known, held, label } = currentCard(), parts: Named[] = [], found = new Map<string, Data>(), times = new Map<string, number>();
  let drawings = 0;
  const all = function* (data: Data): Iterable<Data> {
    yield data;
    for (const child of data.children ?? []) yield* all(child);
  };
  function keysOf(data: Data) {
    const input = new Set<string>(), output = new Set<string>(), set = new Set<string>();
    for (const { anchors = [], port, press, rightPress, drag, edit, words } of all(data)) {
      for (const end of anchors) end.input && input.add(end.input), end.output && output.add(end.output);
      if (port) (port.input ? input : output).add(port.name);
      for (const act of [press, rightPress, drag, edit, words] as (Partial<Act> | undefined)[]) {
        const { name = "", binding = (act?.data as Partial<Act> | undefined)?.binding } = act ?? {};
        const sets = hands.get(act?.action ?? binding ?? name);
        (sets ? Object.keys(sets) : [binding]).forEach(key => key !== undefined && known(key) && set.add(key));
      }
    }
    return { input: [...input], output: [...output], set: [...set] };
  }
  const drawn = ({ text, canvas, image, words, press, drag, edit, rightPress }: Data) => !!(text !== undefined || canvas || image || words || press || drag || edit || rightPress);
  const boxes: Data[] = [], frames = new Map<number, { end: number; data: Data }>();
  function add(data: Data, members = [data], visible = true) {
    const { input: [input], output, set } = keysOf(data), seat = members.length === 1 ? seats.get(members[0]) : undefined, { part, label: title } = seat ?? {};
    const own = input ?? set[0], shared = (key: string) => known(key) ? ">" + key : key;
    const id = members.find(member => member.id !== undefined)?.id;
    const name = id ?? part ?? own ?? (output.length ? shared(output[0]) : String(drawings++)), count = (times.get(name) ?? 0) + 1, key = count > 1 ? name + "#" + count : name;
    times.set(name, count);
    for (const member of members) member.part = key;
    if (!visible) return;
    const sets = [...new Set([...input !== undefined && held(input) ? [input] : [], ...set])];
    parts.push(given({ key, name: id ? label(id) : title ?? (sets.length > 1 ? undefined : own !== undefined ? label(own) : output.length === 1 && outputs.length > 1 ? label(output[0], true) : undefined), sets }));
    found.set(key, data);
  }
  function collect(data: Data) {
    if (!groups.length || !groups.includes(keysOf(data).input[0])) boxes.push(data);
  }
  function walk(data: Data) {
    const { children = [], style = {}, holds, id, port, shows } = data;
    if (port || shows) return;
    if (id !== undefined || seats.has(data) || drawn(data)) return collect(data);
    if (!holds && ["bg", "box_shadow", "border_widths"].some(look => look in style)) {
      const inner = [...all(data)].slice(1);
      if (!inner.some(part => part.id !== undefined || seats.has(part))) return collect(data);
    }
    const start = boxes.length;
    children.forEach(walk);
    if (data.anchors && boxes.length > start + 1) frames.set(start, { end: boxes.length, data });
  }
  const body = face ?? root;
  if (drawn(body) || body.id !== undefined || seats.has(body)) collect(body);
  else {
    body.children?.forEach(walk);
    if (body.anchors && boxes.length > 1) frames.set(0, { end: boxes.length, data: body });
  }
  const joined = new Map<number, Layers>();
  for (const set of layers) if (set.every(([i]) => boxes[i])) for (const [i] of set) joined.set(i, set);
  const placed = (data: Data, [x, y, w, h]: Vector4, left: number, top: number): Data => {
    const { margin, ...style } = data.style ?? {};
    return { ...data, style: { ...style, position: "Absolute", inset: { left: length(x - left), top: length(y - top) }, size: { width: length(w), height: length(h) } } };
  };
  function windowed(box: Data, visible: Vector4, { full, rounds }: Crop): Data {
    const overflow = { x: "Hidden", y: "Hidden" };
    let child = box, bounds = full;
    for (const [x, y, w, h, radius] of rounds) {
      if (child.canvas && !child.canvas.clip && bounds[2] && bounds[3]) {
        const sx = child.canvas.width / bounds[2], sy = child.canvas.height / bounds[3];
        child.canvas = { ...child.canvas, clip: [(x - bounds[0]) * sx, (y - bounds[1]) * sy, w * sx, h * sy, radius * Math.min(sx, sy)] };
      }
      child = { style: { overflow, corner_radii: rounding(radius) }, children: [placed(child, bounds, x, y)] };
      bounds = [x, y, w, h];
    }
    if (rounds.length && bounds.every((side, i) => side === visible[i])) return child;
    return { style: { overflow }, children: [placed(child, bounds, visible[0], visible[1])] };
  }
  boxes.forEach((box, i) => {
    const set = joined.get(i);
    if (!set) return add(box);
    if (set[0][0] !== i) return;
    const left = Math.min(...set.map(([, [x]]) => x)), top = Math.min(...set.map(([, [, y]]) => y));
    const width = Math.max(...set.map(([, [x, , w]]) => x + w)) - left, height = Math.max(...set.map(([, [, y, , h]]) => y + h)) - top;
    if (width <= 0 || height <= 0) return add(box, [box], false);
    const members = set.map(([at]) => boxes[at]), frame = frames.get(i);
    const children = set.map(([at, visible, crop]) => placed(crop ? windowed(boxes[at], visible, crop) : boxes[at], visible, left, top));
    const whole = frame?.end === i + set.length && set.at(-1)?.[0] === frame.end - 1 ? frame.data : undefined;
    add({ ...given({ anchors: whole?.anchors }), style: { position: "Relative", size: { width: length(width), height: length(height) } }, children }, members);
  });
  if (parts.length === 1) delete parts[0].name;

  const unplugged = ({ anchors, part, children, ...data }: Data): Data => ({ ...data, ...children && { children: children.filter(({ port }) => !port).map(unplugged) } });
  const surface = ({ width, height, root }: Made, at: string) => ({ width, height, root: root instanceof Element ? root.build(width, height, 1, at) : root });
  function piece(key: string, room: number) {
    const data = found.get(key), seat = data && seats.get(data);
    if (!data) return;
    if (seat) return { surface: surface(seat.make(seat.least === seat.width ? seat.width : room, seat.height, "none"), "~" + key), least: seat.least };
    const { margin, inset, align_self, position, size, flex_grow, flex_shrink, flex_basis, ...style } = data.style ?? {}, own = unplugged(data), [width, height] = ["width", "height"].map(side => pixelsOf((size as Style | undefined)?.[side]));
    return { surface: { ...width && height && { width, height }, root: { ...own, style: { ...style, position: "Relative", size: { width: "100%", height: "100%" } } } }, least: width ?? 0 };
  }
  const line = (key: string) => {
    const own = found.get(key), seat = own && seats.get(own);
    return surface((seat?.lines ? seat : lineOf(key)).make(fieldSize.width, fieldSize.height, "none"), "=" + key);
  };
  return { parts, piece, line };
}
