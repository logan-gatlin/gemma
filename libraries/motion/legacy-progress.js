import { boolean, choice, gp, input, instruments, ui } from "@gemma/core";

export const inputs = config => ({
  mode: input(choice("hold", "repeat", "ping-pong"), config.mode),
  reverse: input(boolean(), config.reverse),
});

export const outputs = { active: boolean(), finished: boolean() };

const near = (a, b) => Math.abs(a - b) <= 1e-6;

export function execute({ inputs, config, previous, tick, simulationHz, saveState }) {
  const { start, reset, duration, mode, reverse } = inputs;
  const pressed = (start && !previous?.inputs.start) ||
    (config.startPressed && !previous?.config.startPressed);
  let first = previous?.state ?? null;
  if (reset || config.resetPressed) first = null;
  else if (pressed) first = tick;
  if (first !== (previous?.state ?? null)) saveState(first);

  if (duration == null || mode == null || reverse == null) return null;
  if (!(duration > 0)) throw RangeError("Duration must be positive");
  if (first == null) return { progress: reverse ? 1 : 0, active: false, finished: false };

  const period = { hold: Infinity, repeat: duration, "ping-pong": 2 * duration }[mode];
  let time = (tick - first) * 1000 / simulationHz % period;
  if (near(time, 0) || near(time, period)) time = 0;
  else if (near(time, duration)) time = duration;
  const finished = mode === "hold" && time >= duration;
  const way = finished ? duration : time > duration ? 2 * duration - time : time;
  return { progress: (reverse ? duration - way : way) / duration, active: !finished, finished };
}

export function display(context, width) {
  const read = key => instruments.sample(context, key);
  const mode = read("mode"), reverse = read("reverse");
  const legend = (label, end) => ui.fixed(width / 2 - 6, 28, gp.row().sizeFull()
    .style({ justify_content: end ? "FlexEnd" : "FlexStart" })
    .child(gp.text(label).fontSize(14).color("#424b50")));
  const pair = (input, label, output, name) => ui.row([
    ui.ports(legend(label, false), { input }),
    ui.ports(legend(name, true), { output }),
  ]);
  const modes = { hold: "Hold", repeat: "Repeat", "ping-pong": "Ping-pong" };
  return [
    pair("mode", modes[mode] ?? "—", "active", "Active"),
    pair("reverse", reverse == null ? "—" : reverse ? "Reverse" : "Forward", "finished", "Finished"),
  ];
}
