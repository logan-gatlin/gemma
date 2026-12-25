import { choice, gp, input, instruments, texture, transform, transforms, ui, vectors } from "@gemma/core";
import { clip, pin } from "./board.js";
import { pass } from "./pass.js";
import { edgeKinds, resample, taps } from "./resample.js";

const code = edges => taps(edges) + `fn draw(at: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(image0));
  let place = vec2f(dot(settings.across, vec3f(at, 1)), dot(settings.down, vec3f(at, 1)));
  let slope = vec2f(length(settings.across.xy), length(settings.down.xy));
  let cover = ${edges === "Clear" ? "saturate(place / slope + 0.5) - saturate((place - vec2f(size)) / slope + 0.5)" : "vec2f(1)"};
  if (cover.x * cover.y <= 0.0) { return vec4f(0); }
  return cover.x * cover.y * taps(place, settings.reach);
}`;
const nothing = "fn draw(at: vec2f) -> vec4f { return vec4f(0); }";
const still = transforms.identity(2);
const { atan2, cos, floor, hypot, log2, max, min, PI, round, sin } = Math, { minus, plus } = vectors;

function place(image, through, edges) {
  const { width, height } = image.texture, back = transforms.inverse(through), size = [width, height];
  if (!back || ![back.x, back.y, back.origin].flat().every(Number.isFinite)) return pass({ width, height, images: [image], code: nothing });
  const halved = [through.x, through.y].map(axis => max(0, -log2(hypot(...axis))));
  const small = size.map((n, i) => max(1, round(n / 2 ** floor(halved[i]))));
  const [across, down] = small.map((length, i) => {
    const by = (i ? -1 : 1) * length / size[i], line = [by * back.x[i], -by * back.y[i]];
    const start = by * back.origin[i] - (line[0] * width + line[1] * height) / 2 + length / 2;
    return [...line, edges === "Repeated" || edges === "Mirrored" ? start % (2 * length) : start];
  });
  const copy = small.some((length, i) => length < size[i]) ? resample(image, small, { filter: "tent" }) : image;
  return pass({ width, height, images: [copy], code: code(edges), settings: { across, down, reach: halved.map(n => 2 ** (n % 1)) } });
}

const face = { width: 266, height: 182 }, margin = [36, 30], foot = 16, ring = 34, near = ring + 13;
const center = [face.width / 2, (face.height - foot) / 2];
const inside = ([x, y]) => [max(10, min(face.width - 10, x)), max(10, min(face.height - foot - 10, y))];
const scaleOf = ({ width, height }) => min(...[width, height].map((n, i) => 2 * (center[i] - margin[i]) / n));
const flipped = ({ x, y }) => x[0] * y[1] < x[1] * y[0];
const angleOf = through => (flipped(through) ? atan2(-through.y[0], through.y[1]) : atan2(through.x[1], through.x[0])) * 180 / PI;
const tidy = n => Number(n.toFixed(6)) || 0;
const shaped = (through, by) => ({ ...through, x: by(through.x).map(tidy), y: by(through.y).map(tidy) });

function stage(size, through) {
  const scale = scaleOf(size), at = point => transforms.point(through, point).map((n, i) => center[i] + (i ? -1 : 1) * n * scale);
  const middle = inside(at([0, 0])), corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]) => at([x * size.width / 2, y * size.height / 2]));
  const angle = angleOf(through) * PI / 180;
  const pins = corners.map(corner => {
    const away = corner.map((n, i) => n - at([0, 0])[i]), length = hypot(...away) || 1;
    return inside(away.map((n, i) => middle[i] + n * max(1, near / length)));
  });
  const reach = hypot(...corners[0].map((n, i) => n - at([0, 0])[i])), on = away => [middle[0] + away * cos(angle), middle[1] - away * sin(angle)];
  const ends = [1, -1].map(way => inside(on(way * ring))), [ahead, behind] = ends.map(end => hypot(...minus(end, middle))), turned = ahead < 24 && ahead < behind;
  return { scale, middle, corners, pins, small: reach < near, tiny: reach < 24, spoke: on(reach < 24 ? (turned ? -1 : 1) * (reach + 3) : 0), knob: ends[turned ? 1 : 0] };
}

export default {
  name: "Transform Image",
  description: "Move, turn and scale a picture inside its frame",
  tags: ["place", "position", "move", "translate", "offset", "pan", "rotate", "zoom", "scale", "tile", "repeat", "mirror", "flip", "wrap", "extend", "motion tile", "free transform"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5V2H5M13 2H16V5M16 13V16H13M5 16H2V13"/><path d="m9.6 4.6 3.8 5-5 3.8-3.8-5Z" fill="currentColor" fill-opacity=".35"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to move."],
    transform: input(transform(2), still, "How far to move, turn and scale it."),
  },
  config: { edges: "Clear" },
  validate: { edges: choice(...edgeKinds) },
  outputs: { image: [texture(), "The moved picture, in the same frame."] },
  execute({ inputs: { image, transform: through }, config: { edges } }) {
    if ([image, through].includes(null)) return null;
    const same = ["x", "y", "origin"].every(key => `${through[key]}` === `${still[key]}`);
    return { image: same ? image : place(image, through, edges) };
  },
  actions: {
    move({ start: { transform }, inputs: { image }, dx, dy, moved }) {
      if (!image) return {};
      const ways = [dx, -dy], unit = 1 / scaleOf(image.texture);
      return { transform: { ...transform, origin: transform.origin.map((n, i) => moved(n, ways[i], unit, { stops: [0] })) } };
    },
    grow({ start: { transform }, inputs: { image }, data: { i }, dx, dy, moved }) {
      const old = hypot(...transform.x);
      if (!image || !old || !dx && !dy) return {};
      const { middle, pins } = stage(image.texture, transform), arm = pins[i].map((n, k) => n - middle[k]), length = hypot(...arm);
      const size = moved(old, (dx * arm[0] + dy * arm[1]) / length, old / length, { stops: [1], min: 0.01 });
      return { transform: shaped(transform, axis => axis.map(n => n * size / old)) };
    },
    turn({ start: { transform }, inputs: { image }, dx, dy, settled }) {
      if (!image || !dx && !dy) return {};
      const { middle, knob } = stage(image.texture, transform), arm = minus(knob, middle), old = angleOf(transform);
      const [from, to] = [arm, plus(arm, [dx, dy])].map(([x, y]) => atan2(-y, x) * 180 / PI);
      const by = transforms.from({ rotation: settled(old + to - from, 1, 45) - old });
      return { transform: shaped(transform, axis => transforms.direction(by, axis)) };
    },
  },
  display(context) {
    const { ports, output } = context, image = ports.image.value, result = output("image"), locked = ports.transform.connected;
    const through = instruments.sample(context, "transform"), shown = image && through && stage(image.texture, through);
    const over = shown && gp.div().absolute().inset(4).overflowHidden().child(gp.div().absolute().left(-4).top(-4).size(face.width, face.height)
      .child(instruments.face(face.width, face.height, p => {
        const { corners, pins, middle: [x, y], small, tiny, spoke, knob } = shown, { amber, ivory, mint } = instruments, red = "#ff7658", [ink, rail] = locked ? [mint, mint] : [amber, ivory];
        if (!tiny) for (const line of clip([...corners, corners[0]], face)) p.guide(gp.trail(line), ink);
        if (small) p.path(pins.map((at, i) => gp.trail([corners[i], at])).join(""), ink + "90", 1);
        p.guide(gp.oval([x, y], ring) + gp.trail([spoke, knob]), rail);
        pins.forEach(at => pin(p, at, { r: 5.5, locked, dot: amber }));
        if (!tiny) pin(p, [x, y], { locked, cross: true });
        if (!locked) {
          const at = atan2(knob[1] - y, knob[0] - x), rim = by => [x + ring * cos(at + by), y + ring * sin(at + by)], sweep = `M${gp.point(rim(-0.7))}A${ring} ${ring} 0 0 1 ${gp.point(rim(0.7))}`;
          p.guide(sweep, red, 2.4);
          for (const side of [1, -1]) p.head(rim(0.7 * side), at + side * (0.77 + PI / 2), red);
        }
        pin(p, knob, { locked, dot: red });
      }).absolute().inset(0))
      .children([
        gp.div().absolute().inset(0).onDrag(!locked && ui.action("move")),
        ...shown.pins.map((at, i) => instruments.grip(at, !locked && "grow", { i })),
        instruments.grip(shown.knob, !locked && "turn"),
      ]));
    const panel = instruments.picturePanel(null, {
      ...face, note: shown ? "" : "—", of: result,
      paint(p) {
        if (!shown) return;
        const { width, height } = image.texture, w = max(1, width * shown.scale), h = max(1, height * shown.scale);
        const frame = [center[0] - w / 2, center[1] - h / 2, w, h];
        p.draw.checks(...frame, 6);
        if (result) p.draw.image(result, ...frame);
        p.draw.rect(...frame, { stroke: instruments.ivory, strokeWidth: 1.4 });
        const [x, y] = [through.x, through.y].map((axis, i) => (i || !flipped(through) ? 1 : -1) * hypot(...axis)), say = n => instruments.formatNumber("default", n, { digits: 6 }).text;
        const percent = n => say(round(1000 * n) / 10), sizes = percent(x) === percent(y) ? percent(x) : percent(x) + " × " + percent(y);
        const facts = [through.origin.map(n => say(round(n))).join(", ") + " px", say(round(10 * angleOf(through)) / 10) + "°", sizes + " %"];
        facts.forEach((fact, i) => p.text([12, center[0], face.width - 12][i], face.height - 9, fact, locked ? instruments.mint : instruments.amber, 12, ["start", "middle", "end"][i], 100));
      },
      grips: over ? [over] : [],
    });
    return [
      instruments.mount(panel, { image: 50, transform: 120 }, { image: center[1] }),
      ui.select("edges", { options: edgeKinds }),
    ];
  },
};
