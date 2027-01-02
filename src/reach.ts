import type { Kind, Picker } from "./schemes.ts";

export type Scheme = { readonly kind?: Kind; readonly read: Picker | null; readonly write: Picker | null; readonly speed?: number; readonly most?: number; readonly socket?: boolean; readonly own?: boolean } & ({ readonly page: true } | { readonly noun: string });

export const dataRefusal = "A web page can't read Excel, TOML or YAML. Use JSON or CSV";
export const imageRefusal = "A web page can't open this kind of picture. Use PNG, JPEG, WebP, GIF, BMP, HDR or EXR";
export const scanRefusal = "A web page can't open LAZ, E57, SPZ, KSPLAT or SOG scans yet";
export const denied = {
  dataFile: dataRefusal,
  scanFile: scanRefusal,
  imageFile: imageRefusal,
  openFilm: "A web page can't play films yet",
  vectorFile: "A web page can't read vector files yet",
};

const all = {
  "http:": { kind: "web", read: "line", write: null, page: true },
  "https:": { kind: "web", read: "line", write: null, page: true },
  "midi:": { kind: "news", read: "midiInput", write: "midi", noun: "a MIDI input" },
  "serial:": { kind: "news", read: "serial", write: "serial", speed: 9600, noun: "a serial port" },
  "udp:": { kind: "news", read: "line", write: "line", most: 65_507, noun: "a UDP port" },
  "lights:": { kind: "news", read: null, write: "single", own: true, noun: "stage lights" },
  "ws:": { kind: "news", read: "line", write: "line", socket: true, noun: "a WebSocket" },
  "wss:": { kind: "news", read: "line", write: "line", socket: true, noun: "a WebSocket" },
  "server:": { kind: "crowd", read: "line", write: "line", noun: "a web server" },
  "pad:": { kind: "state", read: "pad", write: null, noun: "a gamepad" },
  "key:": { kind: "state", read: "single", write: null, page: true },
  "mouse:": { kind: "state", read: "single", write: null, page: true },
  "camera:": { kind: "sight", read: "camera", write: "line", noun: "a camera" },
  "screen:": { kind: "sight", read: "screen", write: "screenOutput", noun: "a screen capture" },
  "window:": { kind: "sight", read: "window", write: null, noun: "a window capture" },
  "channel:": { kind: "channel", read: "channel", write: "channel", page: true },
  "page:": { kind: "page", read: "line", write: "line", page: true },
  "sound:": { kind: "sound", read: "microphone", write: "sound", noun: "a sound input" },
} as const satisfies Readonly<Record<string, Scheme>>;

export type Sensed = { [K in keyof typeof all]: (typeof all)[K] extends { readonly kind: "state"; readonly page: true } ? K : never }[keyof typeof all];
export const schemes: Readonly<Record<string, Scheme | undefined>> = all;

const schemeOf = (control: string) => schemes[control.slice(0, control.indexOf(":") + 1)];
export function served(control: string) {
  const scheme = schemeOf(control);
  return !!scheme && "page" in scheme;
}
const list = new Intl.ListFormat("en");
export function refusal(controls: Iterable<string>) {
  const nouns = Array.from(controls, schemeOf).flatMap(scheme => scheme && "noun" in scheme ? [scheme.noun] : []);
  return `A web page can't use ${list.format(new Set(nouns))} on this computer`;
}
