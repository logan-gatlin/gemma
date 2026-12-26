import { boolean, instruments, node, number, output, ui, setting, string } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { learn, parted, plate, tall, width } from "./learn.ts";

type Turned = number | { readonly by: number };
const bothWays = (control: string) => /stick (sideways|up and down)|^Pitch bend/.test(control);
const answer = (value: number) => ({ value, pressed: value > 0.5 });

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M4 2v3m0 4v7M9 2v8m0 4v2M14 2v1m0 4v9"/><circle cx="4" cy="7" r="1.6"/><circle cx="9" cy="12" r="1.6"/><circle cx="14" cy="5" r="1.6"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Control", description: "Follow a knob, fader, stick, button or key",
  tags: ["gamepad", "midi", "joystick", "controller", "keyboard", "key", "mouse", "button", "wheel", "learn", "fader", "slider", "input", "knob", "midi cc", "cc"],
  settings: { control: setting(string(), ""), value: setting(number({ unit: "%" }), 0) },
  outputs: {
    value: output(number(), "How far the control is turned, from 0 to 1, or from -1 to 1 for a stick."),
    pressed: output(boolean(), "On while the button is held or the value is above one half."),
  },
  connect({ config, watch, emit }) {
    watch(config.control, (turned: Turned, shown) => emit(answer(typeof turned === "number" ? turned : clamp((shown.value ?? 0) + turned.by))));
  },
  inFilm: true,
  execute: ({ config, arrived }) => arrived ?? answer(config.value),
  display(context) {
    const { config, outputs } = context;
    const min = bothWays(config.control) ? -1 : 0, value = outputs.value ?? config.value;
    return [
      plate(parted(config.control), { asked: ["Move or press", "any control or key"] }),
      ui.ports(instruments.encoder(context, "value", { value, min, max: 1 }), { output: "value" }),
      ui.ports(ui.row([
        learn("control", { wide: config.control ? width - 44 : width }),
        ...config.control ? [ui.fixed(36, tall, instruments.face(36, tall, p => p.lamp(outputs.pressed, 24, tall / 2, 7)))] : [],
      ]), { output: "pressed" }),
    ];
  },
});
