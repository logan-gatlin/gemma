interface Whole { readonly root: Data; readonly face?: Data }
interface Named { readonly key: string; name?: string; readonly sets: readonly string[] }
function pieces({ root, face }: Whole) {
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
  function add(data: Data) {
    const { input: [input], output, set } = keysOf(data), seat = seats.get(data), { part, label: title } = seat ?? {};
    if (input !== undefined && groups.includes(input)) return;
    const own = input ?? set[0], shared = (key: string) => known(key) ? ">" + key : key;
    const name = data.id ?? part ?? own ?? (output.length ? shared(output[0]) : String(drawings++)), count = (times.get(name) ?? 0) + 1, key = count > 1 ? name + "#" + count : name;
    times.set(name, count);
    const sets = [...new Set([...input !== undefined && held(input) ? [input] : [], ...set])];
    parts.push(given({ key, name: data.id ? label(data.id) : title ?? (sets.length > 1 ? undefined : own !== undefined ? label(own) : output.length === 1 && outputs.length > 1 ? label(output[0], true) : undefined), sets }));
    found.set(key, data);
    data.part = key;
  }
  function walk(data: Data) {
    const { children = [], style = {}, holds, id, port, shows } = data;
    if (port || shows) return;
    const alone = id !== undefined || seats.has(data) || drawn(data), inner = [...all(data)].slice(1);
    if (alone || !holds && ["bg", "box_shadow", "border_widths"].some(look => look in style) && !inner.some(part => part.id !== undefined || seats.has(part))) return alone || inner.some(drawn) ? add(data) : undefined;
    children.forEach(walk);
  }
  if (!face && drawn(root)) add(root);
  else (face ?? root).children?.forEach(walk);
  if (parts.length === 1) delete parts[0].name;

  const unplugged = ({ anchors, part, children, ...data }: Data): Data => ({ ...data, ...children && { children: children.filter(({ port }) => !port).map(unplugged) } });
  const surface = ({ width, height, root }: Made, at: string) => ({ type: "surface", width, height, root: root instanceof Element ? root.build(width, height, 1, at) : root });
  function piece(key: string, room: number) {
    const data = found.get(key), seat = data && seats.get(data);
    if (!data) return;
    if (seat) return { widget: surface(seat.make(seat.least === seat.width ? seat.width : room, seat.height, "none"), "~" + key), least: seat.least };
    const { margin, inset, align_self, position, size, flex_grow, flex_shrink, flex_basis, ...style } = data.style ?? {}, own = unplugged(data), [width, height] = ["width", "height"].map(side => pixelsOf((size as Style | undefined)?.[side]));
    return { widget: { type: "surface", ...width && height && { width, height }, root: { ...own, style: { ...style, position: "Relative", size: { width: "100%", height: "100%" } } } }, least: width ?? 0 };
  }
  const line = (key: string) => {
    const own = found.get(key), seat = own && seats.get(own);
    return { ...surface((seat?.lines ? seat : lineOf(key)).make(fieldSize.width, fieldSize.height, "none"), "=" + key), grow: true };
  };
  return { parts, piece, line };
}
