import { choice, gp, input, instruments, mediaError, texture, transform, transforms, ui } from "@gemma/core";
import { clip, grip, pin } from "./board.js";
import { pass } from "./pass.js";
import { kernels, resample } from "./resample.js";

const held = "return clamp(i, vec2i(0), size - 1);";
const folds = {
  clear: held, held,
  repeated: "return (i % size + size) % size;",
  mirrored: "let k = (i % (2 * size) + 2 * size) % (2 * size); return min(k, 2 * size - 1 - k);",
};
const code = outside => kernels + `fn fold(i: vec2i, size: vec2i) -> vec2i { ${folds[outside]} }
fn weigh(away: f32, reach: f32) -> f32 { return mix(cubic(away), 0.5 * tent(0.5 * away), reach - 1.0); }
fn draw(at: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(image0));
  let place = vec2f(dot(settings.across, vec3f(at, 1)), dot(settings.down, vec3f(at, 1)));
  let slope = vec2f(length(settings.across.xy), length(settings.down.xy));
  let cover = ${outside === "clear" ? "saturate(place / slope + 0.5) - saturate((place - vec2f(size)) / slope + 0.5)" : "vec2f(1)"};
  if (cover.x * cover.y <= 0.0) { return vec4f(0); }
  let first = floor(place - 0.5);
  let part = place - 0.5 - first;
  var sum = vec4f(0);
  var total = 0.0;
  var least = vec4f(1e9);
  var most = vec4f(0);
  var spots: array<vec2i, 4>;
  var weights: array<vec2f, 4>;
  for (var i = 0; i < 4; i++) {
    let away = part - f32(i - 1);
    spots[i] = fold(vec2i(first) + i - 1, size);
    weights[i] = vec2f(weigh(away.x, settings.reach.x), weigh(away.y, settings.reach.y));
  }
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      let c = textureLoad(image0, vec2i(spots[x].x, spots[y].y), 0);
      let weight = weights[x].x * weights[y].y;
      sum += weight * c;
      total += weight;
      if (x % 3 != 0 && y % 3 != 0) {
        least = min(least, c);
        most = max(most, c);
      }
    }
  }
  return cover.x * cover.y * clamp(sum / total, least, most);
}`;
const nothing = "fn draw(at: vec2f) -> vec4f { return vec4f(0); }";
const still = transforms.identity(2), choices = Object.keys(folds);
const { abs, atan2, cos, floor, hypot, log2, max, min, PI, round, sin } = Math;

function place(image, through, outside) {
  const { width, height } = image.texture, back = transforms.inverse(through), size = [width, height];
  if (!back || ![back.x, back.y, back.origin].flat().every(Number.isFinite)) return pass({ width, height, images: [image], code: nothing });
  const halved = [through.x, through.y].map(axis => max(0, -log2(hypot(...axis))));
  const small = size.map((n, i) => max(1, round(n / 2 ** floor(halved[i]))));
  const [across, down] = small.map((length, i) => {
    const by = (i ? -1 : 1) * length / size[i], line = [by * back.x[i], -by * back.y[i]];
    const start = by * back.origin[i] - (line[0] * width + line[1] * height) / 2 + length / 2;
    return [...line, outside === "repeated" || outside === "mirrored" ? start % (2 * length) : start];
  });
  const copy = small.some((length, i) => length < size[i]) ? resample(image, small, { filter: "tent" }) : image;
  return pass({ width, height, images: [copy], code: code(outside), settings: { across, down, reach: halved.map(n => 2 ** (n % 1)) } });
}

const face = { width: 266, height: 182 }, margin = [36, 30], foot = 16, ring = 34, near = 14;
const center = [face.width / 2, (face.height - foot) / 2];
const inside = ([x, y]) => [max(10, min(face.width - 10, x)), max(10, min(face.height - foot - 6, y))];
const scaleOf = ({ width, height }) => min(...[width, height].map((n, i) => 2 * (center[i] - margin[i]) / n));
const flipped = ({ x, y }) => x[0] * y[1] < x[1] * y[0];
const angleOf = through => (flipped(through) ? atan2(-through.y[0], through.y[1]) : atan2(through.x[1], through.x[0])) * 180 / PI;
const tidy = n => Number(n.toFixed(6)) || 0;

function stage(size, through) {
  const scale = scaleOf(size), at = point => transforms.point(through, point).map((n, i) => center[i] + (i ? -1 : 1) * n * scale);
  const middle = inside(at([0, 0])), corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]) => at([x * size.width / 2, y * size.height / 2]));
  const angle = angleOf(through) * PI / 180;
  const pins = corners.map(corner => {
    const away = corner.map((n, i) => n - at([0, 0])[i]), length = hypot(...away) || 1;
    return inside(away.map((n, i) => middle[i] + n * max(1, near / length)));
  });
  return { scale, middle, corners, pins, knob: [middle[0] + ring * cos(angle), middle[1] - ring * sin(angle)] };
}

const travel = ({ dx, dy }, side) => [dx * side, dy * side];

export default {
  name: "Place Image",
  description: "Move, turn and scale a picture inside its frame",
  tags: ["transform", "position", "translate", "offset", "pan", "rotate", "zoom", "scale", "tile", "repeat", "mirror", "flip", "wrap", "extend", "motion tile", "free transform"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5V2H5M13 2H16V5M16 13V16H13M5 16H2V13"/><path d="m9.6 4.6 3.8 5-5 3.8-3.8-5Z" fill="currentColor" fill-opacity=".35"/>
  </svg>`,
  inputs: { image: texture(), transform: input(transform(2), still), outside: input(choice(...choices), "clear") },
  outputs: { image: texture() },
  execute({ inputs: { image, transform: through, outside } }) {
    if ([image, through, outside].includes(null)) return null;
    const same = ["x", "y", "origin"].every(key => `${through[key]}` === `${still[key]}`);
    return { image: same ? image : place(image, through, outside) };
  },
  actions: {
    move({ start, inputs, shift, dx, dy }) {
      if (!inputs.image || !dx && !dy) return {};
      const scale = scaleOf(inputs.image.texture), moved = [dx * face.width, -dy * face.height];
      const origin = start.transform.origin.map((n, i) => {
        if (!moved[i]) return n;
        const next = n + moved[i] / scale * (shift ? 0.1 : 1);
        return !shift && abs(next) * scale < 4 ? 0 : round(next);
      });
      return { transform: { ...start.transform, origin } };
    },
    grow({ start, inputs, shift, data: { i }, ...event }) {
      if (!inputs.image) return {};
      const through = start.transform, { middle, pins } = stage(inputs.image.texture, through);
      const arm = pins[i].map((n, k) => n - middle[k]), length = hypot(...arm), pull = travel(event, 26);
      const by = max(0, 1 + (pull[0] * arm[0] + pull[1] * arm[1]) / length ** 2 * (shift ? 0.1 : 1)), old = hypot(...through.x);
      if (by === 1 || !old) return {};
      const wanted = max(0.01, old * by), size = shift ? wanted : abs(wanted - 1) < 0.03 ? 1 : round(100 * wanted) / 100;
      return { transform: { ...through, x: through.x.map(n => tidy(n * size / old)), y: through.y.map(n => tidy(n * size / old)) } };
    },
    turn({ start, shift, ...event }) {
      const through = start.transform, old = angleOf(through), pull = travel(event, 26), step = shift ? 15 : 1;
      if (!pull.some(Boolean)) return {};
      const next = atan2(ring * sin(old * PI / 180) - pull[1], ring * cos(old * PI / 180) + pull[0]) * 180 / PI;
      const by = transforms.from({ rotation: round(next / step) * step - old });
      return { transform: { ...through, x: transforms.direction(by, through.x).map(tidy), y: transforms.direction(by, through.y).map(tidy) } };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value, result = output("image"), locked = ports.transform.connected;
    const through = instruments.sample(context, "transform"), shown = image && through && stage(image.texture, through);
    const over = shown && gp.div().absolute().inset(4).overflowHidden().child(gp.div().absolute().left(-4).top(-4).size(face.width, face.height)
      .child(instruments.face(face.width, face.height, p => {
        const { corners, pins, middle: [x, y], knob } = shown, { amber, ivory } = instruments;
        for (const line of clip([...corners, corners[0]], face)) {
          const outline = "M" + line.map(point => point.map(n => n.toFixed(1)).join(" ")).join("L");
          p.path(outline, "#0b1013b0", 3.6);
          p.path(outline, amber, 1.6);
        }
        p.draw.circle(x, y, ring, { stroke: "#0b1013a0", strokeWidth: 4 });
        p.draw.circle(x, y, ring, { stroke: ivory, strokeWidth: 1.6 });
        p.path(`M${x} ${y}L${knob.join(" ")}`, "#0b1013a0", 3.6);
        p.path(`M${x} ${y}L${knob.join(" ")}`, ivory, 1.6);
        pins.forEach(at => pin(p, at, { r: 5.5, locked, dot: amber }));
        pin(p, [x, y], { locked, cross: true });
        pin(p, knob, { locked, dot: "#ff7658" });
      }).absolute().inset(0))
      .children(locked ? [] : [
        gp.div().absolute().inset(0).cursor("grab").onDrag(ui.action("move")),
        ...shown.pins.map((at, i) => grip(at, "grow", 13, { i })),
        grip(shown.knob, "turn", 13),
      ]));
    const panel = instruments.picturePanel(null, shown ? "" : instruments.lacking(ports) ?? "—", {
      ...face, fault: result && mediaError(result),
      paint(p) {
        if (!shown) return;
        const { width, height } = image.texture, w = max(1, width * shown.scale), h = max(1, height * shown.scale);
        const frame = [center[0] - w / 2, center[1] - h / 2, w, h];
        p.checks(...frame, 6);
        if (result) p.draw.image(result, ...frame);
        p.draw.rect(...frame, { stroke: instruments.ivory, strokeWidth: 1.4 });
        const [x, y] = [through.x, through.y].map((axis, i) => (i || !flipped(through) ? 1 : -1) * hypot(...axis)), say = n => instruments.formatNumber("default", n, { compact: true, digits: 6 }).text;
        const percent = n => say(round(1000 * n) / 10), sizes = percent(x) === percent(y) ? percent(x) : percent(x) + " × " + percent(y);
        const facts = [through.origin.map(n => say(round(n))).join(", ") + " px", say(round(10 * angleOf(through)) / 10) + "°", sizes + " %"];
        facts.forEach((fact, i) => p.text([12, center[0], face.width - 12][i], face.height - 9, fact, locked ? instruments.mint : instruments.amber, 12, ["start", "middle", "end"][i], 100));
      },
      grips: over ? [over] : [],
    });
    return [
      instruments.mount(panel, { image: 50, transform: 120 }, { image: center[1] }),
      instruments.bank("outside", choices, { labels: ["Clear", "Held", "Repeated", "Mirrored"] }),
    ];
  },
};
