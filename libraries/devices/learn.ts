import { clamp, gp, input, instruments, number, ui, type Tools } from "@gemma/core";

const { amber, low, mint } = instruments;
export const width = 212;
export const tall = 34;
const name = 50;

const screen = (across: number, paint: (p: Tools) => void) => instruments.face(across, name, p => {
  p.well(0, 0, across, name);
  paint(p);
});

const pair = (p: Tools, above: string, below: string, color: string, other: string) => {
  if (above) p.text(above, p.width / 2, 22, color, 14, "middle", p.width - 20);
  else p.note("—", { y: 17 });
  p.text(below, p.width / 2, 39, other, 12, "middle", p.width - 20, false);
};

export function plate([above, below]: readonly string[], { asked, across = width }: { readonly asked?: readonly [string, string]; readonly across?: number } = {}) {
  const said = screen(across, p => {
    if (below) pair(p, above, below, mint, low);
    else if (above) p.text(above, across / 2, name / 2 + 5, mint, 14, "middle", across - 20);
    else p.note("—");
  });
  if (!asked) return ui.fixed(across, name, said);
  const ask = screen(across, p => pair(p, ...asked, amber, amber));
  return ui.fixed(across, name, gp.div().relative().size(across, name).child(said)
    .child(ask.absolute().inset(0).opacity(0).armed(look => look.opacity(1))));
}

export function parted(control: string) {
  const at = control.indexOf(" on ");
  return at < 0 ? [control] : [control.slice(0, at), control.slice(at + 4)];
}

export const learn = (binding: string, { wide = width, wish, locked = false }: { readonly wide?: number; readonly wish?: { readonly part?: string; readonly device?: string }; readonly locked?: boolean } = {}) =>
  instruments.springKeys([[ui.learn(binding, wish), "Learn", locked]], { width: wide });

export const chosen = (device: string, of: "midi" | "serial", part: string | null) => ui.row([
  instruments.springKeys([[ui.device("device", of), device || "Choose a device"]], { width: device ? width - 30 : width }),
  ...device ? [instruments.sendLamp(part ? towards(part, device) : undefined)] : [],
]);
export const towards = (part: string, device: string) => `${part} to ${device}`;

export const nearest = (n: number, { min, max }: { readonly min: number; readonly max: number }) => clamp(Math.round(n), min, max);
const channels = { min: 1, max: 16 };
export const channelInput = input(number(), 1, "The MIDI channel, from 1 to 16.");
export const channelField = () => ui.number("channel", { format: "integer", ...channels });
export function onChannel(part: string, given: number | null) {
  if (given === null) return null;
  const channel = nearest(given, channels);
  return channel === 1 ? part : `${part} (channel ${channel})`;
}
