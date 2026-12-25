import { boolean, clamp, instruments, number, ui } from "@gemma/core";
import { learn, parted, plate, tall, width } from "./learn.js";

const bothWays = control => /stick (sideways|up and down)|^Pitch bend/.test(control);
const answer = value => ({ value, pressed: value > 0.5 });

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2v3m0 4v7M9 2v8m0 4v2M14 2v1m0 4v9"/><circle cx="4" cy="7" r="1.6"/><circle cx="9" cy="12" r="1.6"/><circle cx="14" cy="5" r="1.6"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Control", description: "Follow a knob, fader, stick, button or key",
  tags: ["midi", "gamepad", "joystick", "controller", "keyboard", "key", "mouse", "button", "wheel", "fader", "slider", "learn", "input"],
  config: { control: "", value: 0 },
  validate: { control: value => typeof value === "string", value: value => Number.isFinite(value) },
  outputs: {
    value: [number(), "How far the control is turned, from 0 to 1, or from -1 to 1 for a stick."],
    pressed: [boolean(), "On while the button is held or the value is above one half."],
  },
  connect({ config, watch, emit }) {
    watch(config.control, (value, shown) => emit(answer(Number.isFinite(value.by) ? clamp(shown.value + value.by) : value)));
  },
  execute: ({ config, arrived }) => arrived ?? answer(config.value),
  display(context) {
    const { config, output } = context;
    const min = bothWays(config.control) ? -1 : 0, value = output("value") ?? config.value;
    return [
      plate(parted(config.control), { asked: ["Move or press", "any control or key"] }),
      ui.ports(instruments.encoder(context, "value", { value, min, max: 1, step: 0.02 }), { output: "value" }),
      ui.ports(ui.row([
        learn("control", { wide: config.control ? width - 44 : width }),
        ...config.control ? [ui.fixed(36, tall, instruments.face(36, tall, p => p.lamp(24, tall / 2, output("pressed"), 7)))] : [],
      ]), { output: "pressed" }),
    ];
  },
};
