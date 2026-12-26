import { chunk, cuts, range, type Graph } from "./onnx-graph.ts";

const window = 14, heads = 12, dim = 768, each = dim / heads, patch = 16;

function relative(g: Graph, name: string, side: number) {
  const [length] = g.shape(name), span = 2 * side - 1;
  let table = g.weight(name, true);
  if (length !== span) {
    table = g.op("Resize", [g.reshape(g.transpose(table, 1, 0), 1, each, 1, length), null, null, g.ints(1, each, 1, span)], { mode: "linear", coordinate_transformation_mode: "half_pixel" });
    table = g.transpose(g.reshape(table, each, span), 1, 0);
  }
  const index = g.constant(BigInt64Array.from({ length: side * side }, (_, i) => BigInt(Math.floor(i / side) - i % side + side - 1)), [side, side]);
  return g.reshape(g.transpose(g.cast(g.op("Gather", [table, index])), 0, 2, 1), 1, side, each, side);
}

function attention(g: Graph, x: string, name: string, batch: number, side: number) {
  const tokens = side * side, all = g.transpose(g.reshape(g.linear(x, name + ".qkv"), batch, tokens, 3, heads, each), 2, 0, 3, 1, 4);
  const [q, k, v] = range(3).map(i => g.reshape(g.op("Gather", [all, g.constant(BigInt64Array.of(BigInt(i)), [])], { axis: 0 }), batch * heads, tokens, each));
  const down = relative(g, name + ".rel_pos_h", side), across = relative(g, name + ".rel_pos_w", side);
  const parts = cuts(batch * heads, chunk(tokens * tokens)).map(([from, to]) => {
    const n = to - from, own = (part: string) => n === batch * heads ? part : g.slice(part, 0, from, to), query = own(q);
    const grid = g.reshape(query, n, side, side, each);
    const rows = g.reshape(g.op("MatMul", [grid, down]), n, side, side, side, 1);
    const columns = g.reshape(g.transpose(g.op("MatMul", [g.transpose(grid, 0, 2, 1, 3), across]), 0, 2, 1, 3), n, side, side, 1, side);
    let score = g.op("MatMul", [g.op("Mul", [query, g.numbers([each ** -0.5], [])]), g.transpose(own(k), 0, 2, 1)]);
    score = g.op("Add", [g.op("Add", [g.reshape(score, n, side, side, side, side), rows]), columns]);
    return g.settle(g.op("MatMul", [g.op("Softmax", [g.reshape(score, n, tokens, tokens)], { axis: -1 }), own(v)]));
  });
  return g.linear(g.reshape(g.transpose(g.reshape(g.concat(parts, 0), batch, heads, tokens, each), 0, 2, 1, 3), batch, tokens, dim), name + ".proj");
}

function layer(g: Graph, x: string, n: number, side: number) {
  const name = "backbone.encoder.layer." + n, global = n % 3 === 2;
  let y = g.norm(x, name + ".norm1", 1e-6);
  if (global) y = g.reshape(attention(g, g.reshape(y, 1, side * side, dim), name + ".attention", 1, side), 1, side, side, dim);
  else {
    const count = Math.ceil(side / window), full = count * window, extra = full - side;
    if (extra) y = g.op("Pad", [y, g.ints(0, 0, 0, 0, 0, extra, extra, 0)]);
    y = g.reshape(g.transpose(g.reshape(y, count, window, count, window, dim), 0, 2, 1, 3, 4), count * count, window * window, dim);
    y = attention(g, y, name + ".attention", count * count, window);
    y = g.reshape(g.transpose(g.reshape(y, count, count, window, window, dim), 0, 2, 1, 3, 4), 1, full, full, dim);
    if (extra) for (const axis of [1, 2]) y = g.slice(y, axis, 0, side);
  }
  x = g.op("Add", [x, y]);
  x = g.op("Add", [x, g.linear(g.gelu(g.linear(g.norm(x, name + ".norm2", 1e-6), name + ".mlp.fc1")), name + ".mlp.fc2")]);
  if (!global) return x;
  y = x;
  for (const i of [1, 2, 3]) {
    y = g.transpose(g.conv(g.transpose(y, 0, 3, 1, 2), `${name}.residual.conv${i}`, { pad: i === 2 ? 1 : 0 }), 0, 2, 3, 1);
    y = g.norm(y, `${name}.residual.norm${i}`, 1e-6);
    if (i < 3) y = g.gelu(y);
  }
  return g.op("Add", [x, y]);
}

export function vitmatte(g: Graph, size: number) {
  const side = size / patch, image = g.input("image", [1, 4, size, size]);
  const basic = (x: string, name: string, stride: number) => g.op("Relu", [g.batchNorm(g.conv(x, name + ".conv", { pad: 1, stride }), name + ".batch_norm")]);
  const details = [image];
  for (const i of range(3)) {
    const name = "decoder.convstream.convs." + i, at = size / 2 ** (i + 1);
    details.push(g.keep(basic(details[i], name, 2), 1, g.shape(name + ".conv.weight")[0], at, at));
  }
  const table = g.transpose(g.reshape(g.slice(g.weight("backbone.embeddings.position_embeddings", true), 1, 1, 197), 1, 14, 14, dim), 0, 3, 1, 2);
  const place = g.op("Resize", [table, null, null, g.ints(1, dim, side, side)], { mode: "cubic", cubic_coeff_a: -0.75, coordinate_transformation_mode: "half_pixel" });
  let x = g.transpose(g.op("Add", [g.conv(image, "backbone.embeddings.projection", { stride: patch }), g.cast(place)]), 0, 2, 3, 1);
  for (const n of range(12)) x = g.keep(layer(g, x, n, side), 1, side, side, dim);
  x = g.transpose(x, 0, 3, 1, 2);
  let channels = dim;
  for (const i of range(4)) {
    const name = `decoder.fusion_blocks.${i}.conv`, at = side * 2 ** (i + 1);
    x = basic(g.concat([details[3 - i], g.resize(x, channels, [at, at], false)], 1), name, 1);
    channels = g.shape(name + ".conv.weight")[0];
    x = g.keep(x, 1, channels, at, at);
  }
  const head = "decoder.matting_head.matting_convs.";
  x = g.op("Relu", [g.batchNorm(g.conv(x, head + 0, { pad: 1 }), head + 1)]);
  g.output("alpha", g.op("Sigmoid", [g.conv(x, head + 3)]), [1, 1, size, size]);
}
