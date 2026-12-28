import { input, number, string, write } from "@gemma/core";
import { sendLamp } from "@gemma/core/internal.ts";
import { field, row } from "@gemma/ui";

export const ports = { min: 1, max: 65535 };
export const host = (words: string, start = "127.0.0.1") => input(string(), start, words);
export const sendTo = (host: string | null, everyone?: string) => row(field("sendTo", { hint: everyone }), host?.trim() || host !== null && everyone ? sendLamp() : null);
export const portInput = (port: number, words: string) => input(number({ step: 1 }), port, words);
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
