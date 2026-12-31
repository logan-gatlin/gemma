import { write } from "@gemma/core";
import { sendLamp, withFallback } from "@gemma/core/internal.ts";
import { field, row } from "@gemma/ui";

export const ports = { min: 1, max: 65535 };
export function sendTo(host: string | undefined, everyone?: string, fallback?: string) {
  const options = { hint: everyone };
  const target = host ?? fallback;
  return row(field("sendTo", fallback === undefined ? options : withFallback(fallback, options)), target?.trim() || everyone ? sendLamp() : null);
}
export const isPort = (port: number | undefined) => port !== undefined && Number.isInteger(port) && port >= ports.min && port <= ports.max;
export const nowhere = "Say where to send this.";
export const noPort = "A port is a whole number from 1 to 65535.";
export const slashed = (address: string) => "/" + address.trim().replace(/^\/+/, "");

export function send(host: string, port: number, packet: Buffer) {
  if (!isPort(port)) throw noPort;
  if (!host.trim()) throw nowhere;
  write(`udp:${host.trim()}:${port}?append`, [packet]);
}
