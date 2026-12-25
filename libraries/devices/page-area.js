import { clamp, gp, instruments, output, ui, vector } from "@gemma/core";

const { amber, dim, low, mint } = instruments, width = 236, height = 148, edge = 12, most = 8192;
const sides = key => ui.ports(ui.row(["Width", "Height"].map((label, i) => ui.number(key, { path: [i], label, min: 1, max: most, step: 1 })), { gap: "joined" }), { output: key });
const scaleOf = ({ window: [wide, high] }) => Math.min((width - 2 * edge) / wide, (height - 2 * edge) / high);

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="1.8" y="2.8" width="14.4" height="12.4" rx="1.6"/><path d="M1.8 6h14.4"/><rect x="5" y="8.4" width="6.4" height="4.2" fill="currentColor"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Page Area", description: "Find how large the scene is on a web page, and where in the window it lies",
  tags: ["web", "website", "html", "browser", "window size", "canvas size", "screen size", "viewport", "resolution", "responsive", "resize", "width", "height", "input"],
  config: { size: [1440, 900], position: [0, 0], window: [1920, 1080] },
  validate: { size: vector(2), position: vector(2), window: vector(2) },
  outputs: {
    size: output(vector(2), "The width and height of the scene, in pixels."),
    position: output(vector(2), "Where the middle of the scene is, in pixels from the middle of the window."),
    window: output(vector(2), "The width and height of the window, in pixels."),
  },
  connect({ watch, emit }) {
    watch("Page area", ([wide, high, x, y, ...window]) => emit({ size: [wide, high], position: [x, y], window }));
  },
  inFilm: true,
  execute: ({ config: { size, position, window }, arrived }) => arrived ?? { size, position, window },
  actions: {
    move: ({ start, dx, dy, moved }) => {
      const unit = 1 / scaleOf(start);
      return { position: [moved(start.position[0], dx, unit, { stops: [0] }), moved(start.position[1], -dy, unit, { stops: [0] })] };
    },
    stretch: ({ start, dx, dy, moved }) => {
      const unit = 2 / scaleOf(start), room = { min: 1, max: most };
      return { size: [moved(start.size[0], dx, unit, room), moved(start.size[1], dy, unit, room)].map(Math.round) };
    },
  },
  display({ config, outputs }) {
    const { size, position, window } = { ...config, ...outputs.size && outputs }, scale = scaleOf({ window }), [w, h] = window.map(n => n * scale), [x, y] = [width / 2 + position[0] * scale, height / 2 - position[1] * scale];
    const spans = [[x, size[0], width], [y, size[1], height]].map(([at, long, room]) => [at - long * scale / 2, at + long * scale / 2].map(n => clamp(n, 4, room - 4)));
    const face = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      p.draw.rect((width - w) / 2, (height - h) / 2, w, h, { radius: 3, fill: "#2c4345", stroke: dim });
      p.draw.rect(spans[0][0], spans[1][0], spans[0][1] - spans[0][0], spans[1][1] - spans[1][0], { radius: 2, fill: mint + "30", stroke: mint, strokeWidth: 1.5 });
      p.text(position.map(Math.round).join(", "), clamp((spans[0][0] + spans[0][1]) / 2, 44, width - 44), clamp((spans[1][0] + spans[1][1]) / 2 + 5, 20, height - 10), low, 12);
      p.bead(spans[0][1], spans[1][1], 6, false, amber);
    });
    const [[from, to], [over, under]] = spans, parts = [
      face, gp.div().absolute().left(from).top(over).size(to - from, under - over).cursor("grab").onDrag(ui.action("move")),
      instruments.grip([to, under], "stretch").cursor("ResizeUpLeftDownRight"),
    ];
    return [
      instruments.mount(ui.fixed(width, height, gp.div().relative().size(width, height).children(parts)), {}, { position: height / 2 }),
      sides("size"), sides("window"),
    ];
  },
};
