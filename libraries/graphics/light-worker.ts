import type { Door } from "@gemma/core";
import { readDeepPng, type Room } from "./deep-png.ts";
import { readExr } from "./open-exr.ts";
import { readRadiance } from "./radiance.ts";

export type Kind = keyof typeof readers;
interface Found { readonly fault?: undefined; readonly width: number; readonly height: number; readonly data: Uint16Array; readonly brightest: number; readonly clipped?: boolean }
export type Answer = Found | { readonly fault: string; readonly data?: undefined };
interface Request { readonly id: number; readonly kind: Kind; readonly bytes: Uint8Array; readonly megapixels: number }
export type Reader = Door<Request, Answer & { readonly id: number }>;
type Desk = Door<Answer & { readonly id: number }, Request & { readonly port?: Desk }>;
declare const self: Desk;
const readers = { hdr: readRadiance, exr: readExr, png: readDeepPng };

function brightestOf({ buffer }: Uint16Array) {
  const words = new Uint16Array(buffer);
  let most = 0;
  for (let i = 0; i < words.length; i += 4) for (let k = i; k < i + 3; k++) if (words[k] < 0x8000 && words[k] > most) most = words[k];
  return new Float16Array(Uint16Array.of(most).buffer)[0];
}

function read({ kind, bytes, megapixels }: Request): Answer {
  const roomFor: Room = (width, height) => {
    if (!(width > 0 && height > 0)) throw "This picture is damaged";
    if (width * height > megapixels * 1e6) throw `This picture has more than ${megapixels} megapixels`;
  };
  try {
    const picture = readers[kind](Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength), roomFor);
    return { ...picture, brightest: brightestOf(picture.data) };
  } catch (error) {
    return { fault: typeof error === "string" ? error : "This picture is damaged" };
  }
}

function listen(port: Desk) {
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    const answer = read(data);
    port.postMessage({ id: data.id, ...answer }, answer.data ? [answer.data.buffer] : []);
  };
}
listen(self);
