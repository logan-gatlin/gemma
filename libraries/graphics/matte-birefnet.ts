import type { Numbers } from "@gemma/core";
import { chunk, cuts, range, type Graph } from "./onnx-graph.ts";

const window = 12, shift = 6, tokens = window * window;
const stages = [[192, 2, 6], [384, 2, 12], [768, 18, 24], [1536, 2, 48]];
const strips = 4;

function relative() {
  return BigInt64Array.from({ length: tokens * tokens }, (_, i) => {
    const a = Math.floor(i / tokens), b = i % tokens;
    const down = Math.floor(a / window) - Math.floor(b / window) + window - 1, across = a % window - b % window + window - 1;
    return BigInt(down * (2 * window - 1) + across);
  });
}

function seam(vertical: boolean) {
  return Float32Array.from({ length: tokens * tokens }, (_, i) => {
    const side = [Math.floor(i / tokens), i % tokens].map(n => (vertical ? Math.floor(n / window) : n % window) >= window - shift);
    return side[0] === side[1] ? 0 : -100;
  });
}

function backbone(g: Graph) {
  function attention(x: string, name: string, dim: number, heads: number, [rows, columns]: Numbers, shifted: boolean, last: boolean) {
    const each = dim / heads, { shared } = g;
    shared.index ??= g.constant(relative());
    shared[name] ??= g.reshape(g.transpose(g.op("Gather", [g.weight(name + ".relative_position_bias_table"), shared.index]), 1, 0), 1, 1, heads, tokens, tokens);
    const all = g.reshape(g.linear(x, name + ".qkv"), rows, columns, tokens, 3, heads, each);
    const [q, k, v] = range(3).map(i => g.op("Gather", [all, g.constant(BigInt64Array.of(BigInt(i)), [])], { axis: 3 }));
    const scaled = g.op("Mul", [g.transpose(q, 0, 1, 3, 2, 4), g.numbers([each ** -0.5], [])]);
    let score = g.op("Add", [g.op("MatMul", [scaled, g.transpose(k, 0, 1, 3, 4, 2)]), shared[name]]);
    if (shifted) score = g.op("Add", [score, shared["edge" + columns] ??= g.op("Concat", [
      g.op("Expand", [g.numbers([0], [1, 1, 1, 1, 1]), g.ints(1, columns - 1, 1, tokens, tokens)]), g.numbers(seam(false), [1, 1, 1, tokens, tokens]),
    ], { axis: 1 })]);
    if (last) score = g.op("Add", [score, shared.down ??= g.numbers(seam(true), [1, 1, 1, tokens, tokens])]);
    const mixed = g.op("MatMul", [g.op("Softmax", [score], { axis: -1 }), g.transpose(v, 0, 1, 3, 2, 4)]);
    return g.linear(g.reshape(g.transpose(mixed, 0, 1, 3, 2, 4), rows, columns, tokens, dim), name + ".proj");
  }

  function windows(x: string, name: string, dim: number, heads: number, side: number, shifted: boolean) {
    const count = Math.ceil(side / window), full = count * window, extra = full - side, move = shifted ? shift : 0;
    const turn = (part: string, axis: number, by: number) => by ? g.concat([g.slice(part, axis, by, full), g.slice(part, axis, 0, by)], axis) : part;
    if (extra) x = g.op("Pad", [x, g.ints(0, 0, 0, 0, 0, extra, extra, 0)]);
    const long = ([from, to]: Numbers) => (to - from) * window, parts = cuts(count - (shifted ? 1 : 0), chunk(count * heads * tokens * tokens));
    if (shifted) parts.push([count - 1, count]);
    const done = parts.map(([from, to]) => {
      const last = shifted && to === count, rows = to - from;
      let y = last ? g.concat([g.slice(x, 1, full - move, full), g.slice(x, 1, 0, move)], 1) : g.slice(x, 1, from * window + move, to * window + move);
      y = g.transpose(g.reshape(turn(y, 2, move), rows, window, count, window, dim), 0, 2, 1, 3, 4);
      y = attention(g.reshape(y, rows, count, tokens, dim), name, dim, heads, [rows, count], shifted, last);
      y = g.transpose(g.reshape(y, rows, count, window, window, dim), 0, 2, 1, 3, 4);
      y = turn(g.reshape(y, 1, rows * window, full, dim), 2, move ? full - move : 0);
      return g.settle(extra ? g.slice(y, 2, 0, side) : y);
    });
    if (shifted) {
      const wrapped = done.splice(-1)[0];
      done.unshift(g.slice(wrapped, 1, move, window));
      if (move > extra) done.push(g.slice(wrapped, 1, 0, move - extra));
      else if (extra > move) done.push(g.slice(done.splice(-1)[0], 1, 0, long(parts[parts.length - 2]) - extra + move));
    } else if (extra) done.push(g.slice(done.splice(-1)[0], 1, 0, long(parts[parts.length - 1]) - extra));
    return g.concat(done, 1);
  }

  function block(x: string, name: string, dim: number, heads: number, side: number, shifted: boolean) {
    x = g.op("Add", [x, windows(g.norm(x, name + ".norm1", 1e-5), name + ".attn", dim, heads, side, shifted)]);
    const parts = cuts(side, chunk(side * dim * 4)).map(([from, to]) => {
      const part = g.norm(from === 0 && to === side ? x : g.slice(x, 1, from, to), name + ".norm2", 1e-5);
      return g.settle(g.linear(g.gelu(g.linear(part, name + ".mlp.fc1")), name + ".mlp.fc2"));
    });
    return g.op("Add", [x, g.concat(parts, 1)]);
  }

  return (image: string, size: number) => {
    let side = size / 4, x = g.transpose(g.conv(image, "bb.patch_embed.proj", { stride: 4 }), 0, 2, 3, 1);
    x = g.norm(x, "bb.patch_embed.norm", 1e-5);
    return stages.map(([dim, depth, heads], i) => {
      for (let n = 0; n < depth; n++) x = g.keep(block(x, `bb.layers.${i}.blocks.${n}`, dim, heads, side, n % 2 === 1), 1, side, side, dim);
      const out = g.keep(g.transpose(g.norm(x, "bb.norm" + i, 1e-5), 0, 3, 1, 2), 1, dim, side, side);
      if (i < stages.length - 1) {
        const corner = (row: number, column: number) => g.slice(g.slice(x, 1, row, side, 2), 2, column, side, 2);
        x = g.norm(g.concat([corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)], 3), `bb.layers.${i}.downsample.norm`, 1e-5);
        side /= 2;
        x = g.keep(g.linear(x, `bb.layers.${i}.downsample.reduction`), 1, side, side, 2 * dim);
      }
      return out;
    });
  };
}

function deformable(g: Graph, x: string, name: string, side: number) {
  const [out, channels, kernel] = g.shape(name + ".regular_conv.weight"), pad = kernel >> 1, count = kernel * kernel;
  const weight = g.weight(name + ".regular_conv.weight");
  const mask = g.op("Mul", [g.op("Sigmoid", [g.conv(x, name + ".modulator_conv", { pad })]), g.numbers([2], [])]);
  const offset = g.conv(x, name + ".offset_conv", { pad });
  if (!g.half) return g.op("DeformConv", [x, weight, offset, null, mask], { kernel_shape: [kernel, kernel], pads: [pad, pad, pad, pad] });
  const flat = g.reshape(weight, out, channels * count, 1, 1);
  const base = Float32Array.from({ length: 2 * count }, (_, i) => (i % 2 ? (i >> 1) % kernel : Math.floor((i >> 1) / kernel)) - pad);
  const across = g.constant(Float32Array.from({ length: side }, (_, i) => i), [1, 1, 1, side]);
  const ratio = g.constant(Float32Array.of(2 / side), []), origin = g.constant(Float32Array.of(1 - 1 / side), []);
  return g.concat(cuts(side, chunk(channels * count * side)).map(([from, to]) => {
    const rows = to - from, down = g.constant(Float32Array.from({ length: rows }, (_, i) => from + i), [1, 1, rows, 1]);
    const place = g.op("Add", [g.reshape(g.float(g.slice(offset, 2, from, to)), count, 2, rows, side), g.constant(base, [count, 2, 1, 1])]);
    const scaled = (axis: number, line: string) => g.op("Sub", [g.op("Mul", [g.op("Add", [g.slice(place, 1, axis, axis + 1), line]), ratio]), origin]);
    const grid = g.reshape(g.transpose(g.concat([scaled(1, across), scaled(0, down)], 1), 0, 2, 3, 1), 1, count * rows, side, 2);
    const seen = g.op("GridSample", [x, grid], { mode: "bilinear", padding_mode: "zeros", align_corners: 0 });
    const kept = g.op("Mul", [seen, g.reshape(g.slice(mask, 2, from, to), 1, 1, count * rows, side)]);
    return g.settle(g.op("Conv", [g.reshape(kept, 1, channels * count, rows, side), flat], { kernel_shape: [1, 1] }));
  }), 2);
}

function decode(g: Graph, x: string, name: string, side: number) {
  x = g.op("Relu", [g.batchNorm(g.conv(x, name + ".conv_in", { pad: 1 }), name + ".bn_in")]);
  const joint = g.weight(name + ".dec_att.conv1.weight"), each = g.shape(name + ".dec_att.conv1.weight")[1] / 5;
  const mix = (part: string, i: number) => g.op("Conv", [part, g.slice(joint, 1, i * each, (i + 1) * each)], { kernel_shape: [1, 1] });
  const branches = [name + ".dec_att.aspp1", ...range(3).map(i => `${name}.dec_att.aspp_deforms.${i}`)];
  const pool = name + ".dec_att.global_avg_pool", mean = g.cast(g.op("GlobalAveragePool", [g.float(x)]));
  let sum = mix(g.op("Relu", [g.batchNorm(g.conv(mean, pool + ".1"), pool + ".2")]), 4);
  branches.forEach((branch, i) => {
    sum = g.op("Add", [mix(g.op("Relu", [g.batchNorm(deformable(g, x, branch + ".atrous_conv", side), branch + ".bn")]), i), sum]);
  });
  x = g.settle(g.op("Relu", [g.batchNorm(sum, name + ".dec_att.bn1")]));
  return g.keep(g.batchNorm(g.conv(x, name + ".conv_out", { pad: 1 }), name + ".bn_out"), 1, g.shape(name + ".conv_out.weight")[0], side, side);
}

export function birefnet(g: Graph, size = 2048) {
  const image = g.input("image", [1, 3, size, size]), encode = backbone(g);
  const near = encode(image, size), far = encode(g.resize(image, 3, [size / 2, size / 2]), size / 2);
  const features = stages.map(([dim], i) => {
    const side = size / 4 / 2 ** i;
    return g.keep(g.concat([near[i], g.resize(far[i], dim, [side, side])], 1), 1, 2 * dim, side, side);
  });
  const deepest = size / 32, sides = [0, 1, 2, 3].map(i => size / 4 / 2 ** i);
  const context = features.slice(0, 3).map((x, i) => g.resize(x, 2 * stages[i][0], [deepest, deepest]));
  let x = decode(g, g.concat([...context, features[3]], 1), "squeeze_module.0", deepest);

  const patches = (side: number, name: string) => {
    const n = size / side;
    const split = g.reshape(g.transpose(g.reshape(image, 1, 3, n, side, n, side), 0, 1, 2, 4, 3, 5), 1, 3 * n * n, side, side);
    return g.conv(g.conv(split, name + ".conv1", { pad: 1 }), name + ".conv_out", { pad: 1 });
  };
  for (const level of [4, 3, 2]) {
    const side = sides[level - 1], next = sides[level - 2], name = "decoder.decoder_block" + level;
    x = decode(g, g.concat([x, patches(side, "decoder.ipt_blk" + (level + 1))], 1), name, side);
    const hint = g.op("Relu", [g.batchNorm(g.conv(x, `decoder.gdt_convs_${level}.0`, { pad: 1 }), `decoder.gdt_convs_${level}.1`)]);
    x = g.op("Mul", [x, g.op("Sigmoid", [g.conv(hint, `decoder.gdt_convs_attn_${level}.0`)])]);
    const deep = g.shape(name + ".conv_out.weight")[0];
    x = g.keep(g.op("Add", [g.resize(x, deep, [next, next]), g.conv(features[level - 2], `decoder.lateral_block${level}.conv`)]), 1, deep, next, next);
  }
  x = decode(g, g.concat([x, patches(sides[0], "decoder.ipt_blk2")], 1), "decoder.decoder_block1", sides[0]);

  const last = g.weight("decoder.conv_out1.0.weight"), [, all] = g.shape("decoder.conv_out1.0.weight"), deep = g.shape("decoder.decoder_block1.conv_out.weight")[0];
  const body = g.op("Conv", [x, g.slice(last, 1, 0, deep), g.weight("decoder.conv_out1.0.bias")], { kernel_shape: [1, 1] });
  const fine = g.slice(last, 1, deep, all), detail = g.concat(cuts(size, size / strips).map(([from, to]) => {
    const above = Math.min(2, from), below = Math.min(2, size - to), pad = [1 - above / 2, 1, 1 - below / 2, 1];
    const part = g.conv(g.slice(image, 2, from - above, to + below), "decoder.ipt_blk1.conv1", { pad });
    return g.settle(g.op("Conv", [g.conv(part, "decoder.ipt_blk1.conv_out", { pad }), fine], { kernel_shape: [1, 1] }));
  }), 2);
  g.output("alpha", g.op("Sigmoid", [g.op("Add", [g.resize(body, 1, [size, size]), detail])]), [1, 1, size, size]);
}
