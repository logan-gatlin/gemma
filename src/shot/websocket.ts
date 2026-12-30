import Websocket from "../../libraries/devices/websocket.ts";

const states: Record<string, { message: string; connected: boolean; arrived: string[]; until: number; lost?: string; odd?: string }> = {
  "homeassistant.local:8123/api": { message: '{"room":"Kitchen","light":true}', connected: true, arrived: [], until: 0 },
  "ws://gemma:secret@10.0.0.7:4455/": { message: "Hello", connected: true, arrived: ["Hello"], until: 1 },
  "10.0.0.7:9000": { message: "Hello", connected: true, odd: "2 bytes, not text", arrived: [], until: 1 },
  "10.0.0.7:4455": { message: "Hello", connected: false, lost: "Nobody answers", arrived: [], until: 0 },
};

export default class extends Websocket {
  execute(given: Parameters<Websocket["execute"]>[0]) {
    return given.map(({ address, message: said }, i) => {
      const to = address ?? "", { message, connected, arrived, until, lost = null, odd = null } = states[to];
      this.sockets[i] = { to, message, connected, until, lost, odd, said: typeof said === "string" ? said : null };
      return { message, connected, arrived };
    });
  }
}
