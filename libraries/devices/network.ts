import { write } from "@gemma/core";
import { sendLamp, withFallback } from "@gemma/core/internal.ts";
import { field, row } from "@gemma/ui";

export const ports = { min: 1, max: 65535 };
export function sendTo(host: string | null | undefined, everyone?: string, fallback?: string) {
  const options = { hint: everyone };
  const target = host === undefined ? fallback : host;
  return row(field("sendTo", fallback === undefined ? options : withFallback(fallback, options)), target?.trim() || target !== null && everyone ? sendLamp() : null);
}
export const isPort = (port: number | null) => port !== null && Number.isInteger(port) && port >= ports.min && port <= ports.max;
export const nowhere = "Say where to send this.";
export const noPort = "A port is a whole number from 1 to 65535.";
export const slashed = (address: string) => "/" + address.trim().replace(/^\/+/, "");

export function send(host: string, port: number, packets: readonly Buffer[]) {
  if (!isPort(port)) return noPort;
  if (!host.trim()) return nowhere;
  write(`udp:${host.trim()}:${port}?append`, packets);
  return null;
}
