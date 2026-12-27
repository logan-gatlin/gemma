import { boolean, node, number, output, setting, string } from "@gemma/core";
import { canvas, moved, plate, row } from "@gemma/ui";
import { turn } from "./midi.ts";
import { binding, listen, tall, width } from "./learn.ts";

const bothWays = (control: string) => /stick (sideways|up and down)|^Pitch bend/.test(control);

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
  execute({ control, value: dial }, last) {
    const same = control === last.control, hand = same && last.dial !== dial;
    const { value, signed, pulse } = turn(control, same && !hand ? last.pulse ? 0 : last.value ?? dial : dial, same && last.signed);
    const shown = hand ? dial : value;
    return { value: shown, pressed: shown > 0.5, signed: !!signed, pulse, dial };
  },
  display(given, outputs) {
    const min = bothWays(given.control) ? -1 : 0, value = outputs.value ?? given.value;
    const dial = canvas(width, 80, p => {
      p.show(value, 0, 0, 80, 80, { fill: "knob", min, max: 1, cursor: "ns-resize",
        onDrag: { value: ({ dy }) => moved(value, -dy, 0.01, { min, max: 1, stops: [0] }) } });
      p.show(value, 89, 18, width - 89, 44, { type: number({ min, max: 1, unit: "%" }), id: "value", size: 22, align: "end", onPress: { value: ({ value }) => value } });
    });
    const lamp = canvas(28, tall, p => p.show(outputs.pressed ?? false, 0, 0, 28, tall));
    return plate(binding(given.control), dial.ports({ output: "value" }), row(listen("control", undefined, false, width - 35), lamp).ports({ output: "pressed" }));
  },
});
