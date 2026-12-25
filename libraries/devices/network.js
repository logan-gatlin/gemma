import { createSocket } from "node:dgram";
import { lookup } from "node:dns/promises";
import { input, instruments, number, string, ui } from "@gemma/core";

const patience = 3000;
export const ports = { min: 1, max: 65535 };
export const host = words => input(string(), "127.0.0.1", words);
export const sendTo = host => ui.row([ui.textLine("sendTo"), ...host?.trim() ? [instruments.sendLamp()] : []]);
export const portInput = (port, words) => input(number(), port, words);
export const isPort = port => Number.isInteger(port) && port >= ports.min && port <= ports.max;
export const noPort = "A port is a whole number from 1 to 65535.";
export const slashed = address => "/" + address.trim().replace(/^\/+/, "");

export function sender({ signal, complain }) {
  const socket = createSocket("udp4");
  const open = new Promise(done => socket.bind(0, () => {
    socket.setBroadcast(true);
    done();
  }));
  socket.on("error", () => {});
  signal.addEventListener("abort", () => socket.close());
  let known = {};
  function find(host) {
    if (known.host !== host || known.lost && performance.now() > known.until) {
      const search = known = { host, until: 0 };
      search.address = lookup(host, 4).then(({ address }) => address, () => {
        search.lost = true;
        search.until = performance.now() + patience;
      });
    }
    return known.address;
  }
  return async (packets, port, host) => {
    if (!isPort(port)) return complain(noPort);
    host = host.trim();
    const [address] = await Promise.all([host && find(host), open]);
    if (signal.aborted) return;
    if (!address) return complain(host ? `Nothing with the address "${host}" was found.` : "Say where to send this.");
    for (const packet of packets) {
      const fault = await new Promise(done => socket.send(packet, port, address, done));
      if (signal.aborted) return;
      if (fault) return complain(`${host} could not be reached.`);
    }
    complain(null);
    return !signal.aborted;
  };
}
