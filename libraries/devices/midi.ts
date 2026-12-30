import { read, write } from "@gemma/core";
import { clamp, escapeName } from "@gemma/core/internal.ts";
import { parted } from "./learn.ts";
import { unpack } from "./osc-message.ts";

const axes = ["Left stick sideways", "Left stick up and down", "Right stick sideways", "Right stick up and down"];
const buttons = ["Lower button", "Right button", "Left button", "Upper button", "Left shoulder", "Right shoulder", "Left trigger", "Right trigger", "Select", "Start", "Left stick press", "Right stick press", "Cross up", "Cross down", "Cross left", "Cross right", "Home button"];
const notes = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
export const midi = (name: string) => `midi:${escapeName(name)}` as const;
export const small = (n: number) => Math.round(clamp(n) * 127);

export function send<T>(node: { device: string; wire: string }, given: readonly T[], message: (row: T) => Uint8Array | null) {
  const { device, wire } = node;
  if (wire && wire !== device) write(wire, null);
  node.wire = device;
  const messages: Uint8Array[] = [];
  const rows = given.map(row => {
    const bytes = message(row);
    if (bytes) messages.push(bytes);
    return {};
  });
  if (device) write(device, messages.length ? messages : null);
  return rows;
}

export function played(part: string, device: string, take: (part: string, kind: number, a: number, b: number) => void) {
  const suffix = / \(channel (\d+)\)$/.exec(part), channel = Number(suffix?.[1] ?? 1) - 1;
  const name = suffix ? part.slice(0, suffix.index) : part;
  for (const [status, a, b] of read(midi(device)) ?? []) {
    if ((status & 15) === channel && a !== undefined && (b !== undefined || status >> 4 === 13)) take(name, status >> 4, a, b);
  }
}

function step(code: number, signed: boolean) {
  if (code < 32) return code;
  if (code === 32 || code === 64) return 0;
  if (code >= 96) return code - 128;
  return signed && code > 64 ? 64 - code : code - 64;
}

export function turn(control: string, value: number, signed: boolean) {
  const [part, device] = parted(control);
  let pulse = false;
  if (!device) {
    if (part.startsWith("Key ")) {
      const key = part.slice(4), held = read("key:");
      if (held) value = Number(held.includes(key.length === 1 ? "Key" + key : key));
    } else if (part.includes("mouse button") || part === "Mouse wheel") {
      const mouse = read("mouse:");
      if (mouse) value = part === "Mouse wheel" ? clamp(value + mouse.wheel / 20) : Number(mouse.buttons.some(button => part === button + " mouse button"));
    }
  } else if (device.startsWith("port ")) {
    for (const packet of read(`udp:${device.slice(5)}`) ?? []) unpack(packet, part, ([first], tapped) => {
      if (typeof first === "number" || typeof first === "boolean") {
        value = Number(first);
        pulse = tapped;
      }
    });
  } else if (axes.includes(part) || buttons.includes(part)) {
    const pad = read(`pad:${escapeName(device)}`), axis = axes.indexOf(part);
    if (pad) value = axis < 0 ? pad.buttons[buttons.indexOf(part)]?.value ?? 0 : (pad.axes[axis] ?? 0) * (axis % 2 ? -1 : 1);
  } else played(part, device, (name, kind, a, b) => {
    if (kind === 8 || kind === 9) {
      if (name === `Note ${notes[a % 12]}${Math.floor(a / 12) - 1}`) value = Number(kind === 9 && b > 0);
    } else if (kind === 11) {
      if (name === "Knob " + a || a === 1 && name === "Modulation wheel" || a === 64 && name === "Sustain pedal") value = b / 127;
      if (name === "Endless knob " + a) {
        signed ||= b > 0 && b < 32;
        value = clamp(value + step(b, signed) / 127);
      }
      if ((a === 120 || a === 123) && name.startsWith("Note ")) value = 0;
    } else if (kind === 13 && name === "Key pressure") value = a / 127;
    else if (kind === 14 && name === "Pitch bend") {
      const bend = (b << 7 | a) - 8192;
      value = bend / (bend > 0 ? 8191 : 8192);
    }
  });
  return { value, signed, pulse };
}
