import { createSocket } from "node:dgram";
import { lookup } from "node:dns/promises";
import { input, instruments, number, string, ui, type Connection } from "@gemma/core";

interface Found { readonly host: string; until: number; lost?: boolean; address?: Promise<string | void> }
const patience = 3000;
export const ports = { min: 1, max: 65535 };
export const host = (words: string) => input(string(), "127.0.0.1", words);
export const sendTo = (host: string | null) => ui.row([ui.textLine("sendTo"), ...host?.trim() ? [instruments.sendLamp()] : []]);
export const portInput = (port: number, words: string) => input(number({ step: 1 }), port, words);
export const isPort = (port: number | null) => port !== null && Number.isInteger(port) && port >= ports.min && port <= ports.max;
export const noPort = "A port is a whole number from 1 to 65535.";
export const slashed = (address: string) => "/" + address.trim().replace(/^\/+/, "");

export function sender({ signal, complain }: Pick<Connection, "signal" | "complain">) {
  const socket = createSocket("udp4");
  const open = new Promise<void>(done => socket.bind(0, () => {
    socket.setBroadcast(true);
    done();
  }));
  socket.on("error", () => {});
  signal.addEventListener("abort", () => socket.close());
  let known: Found | undefined;
  function find(host: string) {
    if (known?.host !== host || known.lost && performance.now() > known.until) {
      const search: Found = known = { host, until: 0 };
      search.address = lookup(host, 4).then(({ address }) => address, () => {
        search.lost = true;
        search.until = performance.now() + patience;
      });
    }
    return known.address;
  }
  return async (packets: readonly Buffer[], port: number, host: string) => {
    if (!isPort(port)) return complain(noPort);
    host = host.trim();
    const [address] = await Promise.all([host && find(host), open]);
    if (signal.aborted) return;
    if (!address) return complain(host ? `Nothing with the address "${host}" was found.` : "Say where to send this.");
    for (const packet of packets) {
      const fault = await new Promise<Error | null>(done => socket.send(packet, port, address, done));
      if (signal.aborted) return;
      if (fault) return complain(`${host} could not be reached.`);
    }
    complain(null);
    return !signal.aborted;
  };
}
