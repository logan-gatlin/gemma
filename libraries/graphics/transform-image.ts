import { choice, gp, input, instruments, node, output, texture, transform, transforms, ui, type Picture, type Transform, type Vector2, setting } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { clip, pin } from "./board.ts";
import { edgeKinds, resample, resampling, taps, type Edges } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";

const code = (edges: Edges) => `input image: texture;
input across: vec3f;
input down: vec3f;
input reach: vec2f;
` + taps(edges) + `fn draw(at: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(image));
  let place = vec2f(dot(across, vec3f(at, 1)), dot(down, vec3f(at, 1)));
  let slope = vec2f(length(across.xy), length(down.xy));
  let cover = ${edges === "Clear" ? "saturate(place / slope + 0.5) - saturate((place - vec2f(size)) / slope + 0.5)" : "vec2f(1)"};
  if (cover.x * cover.y <= 0.0) { return vec4f(0); }
  return cover.x * cover.y * taps(place, reach);
}`;
const nothing = "fn draw(at: vec2f) -> vec4f { return vec4f(0); }";
const still = transforms.identity(2);
const { atan2, cos, floor, hypot, log2, max, PI, round, sin } = Math, { minus, plus } = vectors;

function place(image: Picture, through: Transform<2>, edges: Edges) {
  const { width, height } = image.texture, back = transforms.inverse(through), size = [width, height];
  if (!back || ![back.x, back.y, back.origin].flat().every(Number.isFinite)) return pass(nothing, { size }).image;
  const halved = [through.x, through.y].map(axis => max(0, -log2(hypot(...axis))));
  const small = size.map((n, i) => max(1, round(n / 2 ** floor(halved[i]))));
  const [across, down] = small.map((length, i) => {
    const by = (i ? -1 : 1) * length / size[i], line = [by * back.x[i], -by * back.y[i]];
    const start = by * back.origin[i] - (line[0] * width + line[1] * height) / 2 + length / 2;
    return [...line, edges === "Repeated" || edges === "Mirrored" ? start % (2 * length) : start];
  });
  const copy = small.some((length, i) => length < size[i]) ? resample(image, small, { filter: "tent" }) : image;
  return pass(code(edges), { size, image: copy, across, down, reach: halved.map(n => 2 ** (n % 1)) }).image;
}

const face = { width: 266, height: 182, foot: 16 }, ring = 34, near = ring + 13, room = { width: face.width, height: face.height - face.foot };
const inside = (spot: Vector2) => gp.within(spot, room, 10), frameOf = ({ texture }: Picture) => gp.fit(texture, room, 30);
const flipped = ({ x, y }: Transform<2>) => x[0] * y[1] < x[1] * y[0];
const angleOf = (through: Transform<2>) => (flipped(through) ? atan2(-through.y[0], through.y[1]) : atan2(through.x[1], through.x[0])) * 180 / PI;
const tidy = (n: number) => Number(n.toFixed(6)) || 0;
const tidied = ([x, y]: Vector2): Vector2 => [tidy(x), tidy(y)];
const shaped = (through: Transform<2>, by: (axis: Vector2) => Vector2) => ({ ...through, x: tidied(by(through.x)), y: tidied(by(through.y)) });

function stage(image: Picture, through: Transform<2>) {
  const frame = frameOf(image), at = (point: Vector2) => frame.at(transforms.point(through, point)), { width, height } = image.texture;
  const middle = inside(at([0, 0])), corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, y]) => at([x * width / 2, y * height / 2]));
  const angle = angleOf(through) * PI / 180;
  const pins = corners.map(corner => {
    const away = minus(corner, at([0, 0])), length = hypot(...away) || 1;
    return inside(plus(middle, away, max(1, near / length)));
  });
  const reach = hypot(...minus(corners[0], at([0, 0]))), on = (away: number): Vector2 => [middle[0] + away * cos(angle), middle[1] - away * sin(angle)];
  const ends = [1, -1].map(way => inside(on(way * ring))), [ahead, behind] = ends.map(end => hypot(...minus(end, middle))), turned = ahead < 24 && ahead < behind;
  return { frame, middle, corners, pins, small: reach < near, tiny: reach < 24, spoke: on(reach < 24 ? (turned ? -1 : 1) * (reach + 3) : 0), knob: ends[turned ? 1 : 0] };
}

export default node({
  name: "Transform Image",
  description: "Move, turn and scale a picture inside its frame",
  tags: ["place", "offset", "move", "translate", "position", "pan", "rotate", "straighten", "zoom", "scale", "tile", "repeat", "mirror", "flip", "wrap", "extend", "motion tile", "free transform", "turn", "spin"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 5V2H5M13 2H16V5M16 13V16H13M5 16H2V13"/><path d="m9.6 4.6 3.8 5-5 3.8-3.8-5Z" fill="currentColor" fill-opacity=".35"/>
  </svg>`,
  settings: { edges: setting(choice(...edgeKinds), "Clear") },
  inputs: {
    image: input(texture(), null, "The picture to move."),
    transform: input(transform(2), still, "How far to move, turn and scale it."),
  },
  types: {} as { data: { grow: { readonly i: number } } },
  outputs: { image: output(texture(), "The moved picture, in the same frame.") },
  execute({ image, transform: through, edges }) {
    foreseePass(() => [nothing, code(edges), resampling("tent")]);
    if (!image || !through) return null;
    const same = (["x", "y", "origin"] as const).every(key => `${through[key]}` === `${still[key]}`);
    return { image: same ? image : place(image, through, edges) };
  },
  actions: {
    move({ start: { image, transform }, dx, dy, moved }) {
      if (!image || !transform) return {};
      const unit = 1 / frameOf(image).scale, [x, y] = transform.origin;
      return { transform: { ...transform, origin: [moved(x, dx, unit, { stops: [0] }), moved(y, -dy, unit, { stops: [0] })] } };
    },
    grow({ start: { image, transform }, data: { i }, dx, dy, moved }) {
      const old = transform ? hypot(...transform.x) : 0;
      if (!image || !transform || !old || !dx && !dy) return {};
      const { middle, pins } = stage(image, transform), arm = minus(pins[i], middle), length = hypot(...arm);
      const size = moved(old, (dx * arm[0] + dy * arm[1]) / length, old / length, { stops: [1], min: 0.01 });
      return { transform: shaped(transform, ([x, y]) => [x * size / old, y * size / old]) };
    },
    turn({ start: { image, transform }, dx, dy, settled }) {
      if (!image || !transform || !dx && !dy) return {};
      const { middle, knob } = stage(image, transform), arm = minus(knob, middle), old = angleOf(transform);
      const [from, to] = [arm, plus(arm, [dx, dy])].map(([x, y]) => atan2(-y, x) * 180 / PI);
      const by = transforms.from({ rotation: settled(old + to - from, 1, 45) - old });
      return { transform: shaped(transform, axis => transforms.direction(by, axis)) };
    },
  },
  display(context) {
    const { ports, outputs } = context, image = ports.image.value, result = outputs.image, locked = ports.transform.connected;
    const through = instruments.sample(context, "transform"), shown = image && through && stage(image, through);
    const over = shown && gp.div().absolute().inset(4).overflowHidden().child(gp.div().absolute().left(-4).top(-4).size(face.width, face.height)
      .child(instruments.face(face.width, face.height, p => {
        const { corners, pins, middle: [x, y], small, tiny, spoke, knob } = shown, { amber, ivory, mint } = instruments, red = "#ff7658", [ink, rail] = locked ? [mint, mint] : [amber, ivory];
        if (!tiny) for (const line of clip([...corners, corners[0]], face)) p.guide(gp.trail(line), ink);
        if (small) p.path(pins.map((at, i) => gp.trail([corners[i], at])).join(""), ink + "90", 1);
        p.guide(gp.oval([x, y], ring) + gp.trail([spoke, knob]), rail);
        pins.forEach(at => pin(p, at, { r: 5.5, locked, dot: amber }));
        if (!tiny) pin(p, [x, y], { locked, cross: true });
        if (!locked) {
          const at = atan2(knob[1] - y, knob[0] - x), rim = (by: number): Vector2 => [x + ring * cos(at + by), y + ring * sin(at + by)], sweep = `M${gp.point(rim(-0.7))}A${ring} ${ring} 0 0 1 ${gp.point(rim(0.7))}`;
          p.guide(sweep, red, 2.4);
          for (const side of [1, -1]) p.head(...rim(0.7 * side), at + side * (0.77 + PI / 2), red);
        }
        pin(p, knob, { locked, dot: red });
      }).absolute().inset(0))
      .children([
        gp.div().absolute().inset(0).onDrag(!locked && ui.action("move")),
        ...shown.pins.map((at, i) => instruments.grip(at, !locked && "grow", { i })),
        instruments.grip(shown.knob, !locked && "turn"),
      ]));
    const panel = instruments.picturePanel(result, {
      ...face, frame: shown?.frame,
      paint(p) {
        if (!shown) return;
        p.draw.rect(...shown.frame.box, { stroke: instruments.ivory, strokeWidth: 1.4 });
        const [x, y] = [through.x, through.y].map((axis, i) => (i || !flipped(through) ? 1 : -1) * hypot(...axis)), say = (n: number) => instruments.numberText(n, { digits: 6 });
        const percent = (n: number) => say(round(1000 * n) / 10), sizes = percent(x) === percent(y) ? percent(x) : percent(x) + " × " + percent(y);
        const facts = [through.origin.map(n => say(round(n))).join(", ") + " px", say(round(10 * angleOf(through)) / 10) + "°", sizes + " %"];
        facts.forEach((fact, i) => p.text(fact, [12, face.width / 2, face.width - 12][i], face.height - 9, locked ? instruments.mint : instruments.amber, 12, (["start", "middle", "end"] as const)[i], 100));
      },
      grips: over ? [over] : [],
    });
    return [
      instruments.mount(panel, { image: 50, transform: 120 }, { image: room.height / 2 }),
      ui.select("edges"),
    ];
  },
});
