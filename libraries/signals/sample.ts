import { any, boolean, gp, input, instruments, node, output, ui, type Port, type Vector2, union, array, typeOf } from "@gemma/core";

const width = 176, height = 118, live = 19, slip = 88, left = 30;
const from = left + 9, to = width - 9, column = to - 8, top = 62, out = 112, tooth = (to - from) / 30;

function sheet(end: number, dx: number, dy: number) {
  const teeth = Array.from({ length: 31 }, (_, i): Vector2 => [to - i * tooth + dx, end + dy - (i % 2 ? 2.6 : 0)]);
  return gp.trail([[from + dx, top + dy], [to + dx, top + dy], ...teeth], true);
}

interface Printer { readonly ports: { readonly value: Port; readonly trigger: Port }; readonly outputs: { readonly stored: unknown } }
const printer = ({ ports: { value, trigger }, outputs }: Printer) => instruments.face(width, height, p => {
  const { draw, line } = p, { linear } = gp, stored = outputs.stored;
  p.well(0, 0, width, 2 * live);
  const figure = { x: from + 8, width: column - from - 8, size: 22, digits: 10, shape: value.shape };
  p.value(value.value, { ...figure, y: live });
  p.lamp(trigger.value, 12, slip, 6);

  p.opening(left, 48, width - left, 24);
  draw.rect(left + 3, 50, width - left - 6, 17, { radius: 4, fill: linear("#4a5559", "#0b1012") });
  line(left + 8, 54, width - 8, 54, "#93a0a333", 2);
  const end = instruments.travel("paper", stored == null ? 69 : out);
  draw.path(sheet(end, 0.6, 2.2), { fill: "#0b101330" });
  draw.path(sheet(end, 0, 0.8), { fill: "#8f8b78" });
  draw.path(sheet(end, 0, 0), { fill: "#f6f3e6" });
  draw.rect(from, top, to - from, 9, { fill: linear("#2b282280", "#2b282200") });
  const print = slip + end - out;
  if (stored != null && print >= top + 11) p.value(stored, { ...figure, y: print, color: "#2b2822" });
  p.lip(left, 48, width - left, 24);
});

export default node({
  name: "Sample", accent: "#61e3c2",
  description: "Take over a value whenever Trigger turns on, and keep it",
  tags: ["store", "sample and hold", "edge", "memory", "state", "capture", "timestamp", "time"],
  remembers: true,
  inputs: {
    value: input(union(any(), array(any())), null, "The value to take over."),
    trigger: input(boolean(), null, "Takes over the value each time this turns on."),
  },
  outputs: () => ({ stored: output(typeOf("value"), "The value taken over last.") }),
  execute({ inputs, previous, rises }) {
    return { stored: rises("trigger") ? inputs.value : previous?.outputs.stored ?? null };
  },
  display: context => [instruments.mount(ui.fixed(width, height, printer(context)), { value: live, trigger: slip }, { stored: slip })],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 4h14.4M4.4 4v11.4l1.6-1.5 1.5 1.5L9 13.9l1.5 1.5 1.5-1.5 1.6 1.5V4M7 8.4h4"/>
  </svg>`,
});
