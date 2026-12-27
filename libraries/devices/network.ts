import { input, instruments, number, string, ui, write } from "@gemma/core";

export const ports = { min: 1, max: 65535 };
export const host = (words: string) => input(string(), "127.0.0.1", words);
export const sendTo = (host: string | null) => ui.row([ui.textLine("sendTo"), ...host?.trim() ? [instruments.sendLamp()] : []]);
export const portInput = (port: number, words: string) => input(number({ step: 1 }), port, words);
export const isPort = (port: number | null) => port !== null && Number.isInteger(port) && port >= ports.min && port <= ports.max;
export const noPort = "A port is a whole number from 1 to 65535.";
export const slashed = (address: string) => "/" + address.trim().replace(/^\/+/, "");

export function send(host: string, port: number, packets: readonly Buffer[]) {
  if (!isPort(port)) return noPort;
  if (!host.trim()) return "Say where to send this.";
  write(`udp:${host.trim()}:${port}?append`, packets);
  return null;
}
