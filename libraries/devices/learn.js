import { gp, instruments, ui } from "@gemma/core";

const { amber, low, mint } = instruments;
export const width = 212;
export const tall = 34;
const name = 50;

const screen = (across, paint) => instruments.face(across, name, p => {
  p.well(0, 0, across, name);
  paint(p);
});

const pair = (p, above, below, color, other) => {
  if (above) p.text(p.width / 2, 22, above, color, 14, "middle", p.width - 20);
  else p.note("—", { y: 17 });
  p.text(p.width / 2, 39, below, other, 12, "middle", p.width - 20, false);
};

export function plate([above, below], { asked, across = width } = {}) {
  const said = screen(across, p => {
    if (below) pair(p, above, below, mint, low);
    else if (above) p.text(across / 2, name / 2 + 5, above, mint, 14, "middle", across - 20);
    else p.note("—");
  });
  if (!asked) return ui.fixed(across, name, said);
  const ask = screen(across, p => pair(p, ...asked, amber, amber));
  return ui.fixed(across, name, gp.div().relative().size(across, name).child(said)
    .child(ask.absolute().inset(0).opacity(0).armed(look => look.opacity(1))));
}

export function parted(control) {
  const at = control.indexOf(" on ");
  return at < 0 ? [control] : [control.slice(0, at), control.slice(at + 4)];
}

export const learn = (binding, { wide = width, wish, locked = false } = {}) =>
  instruments.springKeys([[ui.learn(binding, wish), "Learn", locked]], { width: wide });

export const chosen = (device, of, part) => ui.row([
  instruments.springKeys([[ui.device("device", of), device || "Choose a device"]], { width: device ? width - 30 : width }),
  ...device ? [instruments.sendLamp(towards(part, device))] : [],
]);
export const towards = (part, device) => `${part} to ${device}`;
export const onChannel = (part, channel) => channel === 1 ? part : `${part} (channel ${channel})`;
