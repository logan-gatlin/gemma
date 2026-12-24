import { boolean, gp, instruments, number, ui } from "@gemma/core";

const { amber, dim, low, mint } = instruments;
const width = 212, name = 50, key = 34;
const bothWays = control => /stick (sideways|up and down)|^Pitch bend/.test(control);
const clamp = value => Math.max(0, Math.min(1, value));
const answer = value => ({ value, pressed: value > 0.5 });

const screen = paint => instruments.face(width, name, p => {
  p.well(0, 0, width, name);
  paint(p);
});

function plate(control) {
  const [part, device] = control.split(" on ");
  const said = screen(({ text }) => {
    if (device) {
      text(width / 2, 22, part, mint, 14, "middle", width - 20);
      text(width / 2, 39, device, low, 12, "middle", width - 20, false);
    } else {
      text(width / 2, name / 2 + 5, part || "Nothing learned", part ? mint : dim, 14, "middle", width - 20);
    }
  });
  const asked = screen(({ text }) => {
    text(width / 2, 22, "Move or press", amber, 14, "middle", width - 20);
    text(width / 2, 39, "any control or key", amber, 12, "middle", width - 20, false);
  });
  return ui.fixed(width, name, gp.div().relative().size(width, name).child(said)
    .child(asked.absolute().inset(0).opacity(0).armed({ opacity: 1 })));
}

function learn() {
  const cap = color => instruments.keycap(false, color);
  return ui.fixed(width - 44, key, gp.div().relative().sizeFull().child(
    gp.row().absolute().inset(0).justifyCenter().child(cap("#efeee6"))
      .child(cap(amber).opacity(0).armed({ opacity: 1 }))
      .child(gp.text("Learn").weight(600).fontSize(13).color(instruments.ink))
      .cursor("pointer").onPress(ui.learn("control")).hover({ opacity: 0.93 }).active({ inset: { top: "2px", bottom: "-2px" } })));
}

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2v3m0 4v7M9 2v8m0 4v2M14 2v1m0 4v9"/><circle cx="4" cy="7" r="1.6"/><circle cx="9" cy="12" r="1.6"/><circle cx="14" cy="5" r="1.6"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Control", description: "Follow a knob, fader, stick, button or key",
  tags: ["midi", "gamepad", "joystick", "controller", "keyboard", "key", "mouse", "button", "wheel", "fader", "slider", "learn", "input"],
  config: { control: "", value: 0 },
  validate: { control: value => typeof value === "string", value: value => Number.isFinite(value) },
  outputs: { value: number(), pressed: boolean() },
  connect({ config, watch, emit }) {
    watch(config.control, (value, shown) => emit(answer(Number.isFinite(value.by) ? clamp(shown.value + value.by) : value)));
  },
  execute: ({ config, arrived }) => arrived ?? answer(config.value),
  display({ config, output }) {
    const min = bothWays(config.control) ? -1 : 0, value = output("value") ?? config.value;
    return [
      plate(config.control),
      ui.ports(ui.row([
        instruments.knob("value", value, { min, max: 1, step: 0.02, size: 82 }),
        ui.number("value", { min, max: 1, step: 0.02, from: value, standalone: true }),
      ]), { output: "value" }),
      ui.ports(ui.row([
        learn(),
        ui.fixed(36, key, instruments.face(36, key, p => p.lamp(24, key / 2, output("pressed"), 7, amber))),
      ]), { output: "pressed" }),
    ];
  },
};
