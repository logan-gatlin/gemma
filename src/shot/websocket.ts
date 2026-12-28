import node from "../../libraries/devices/websocket.ts";

const states: Record<string, object> = {
  "homeassistant.local:8123/api": { message: '{"room":"Kitchen","light":true}', connected: true, arrived: [], until: 0 },
  "ws://gemma:secret@10.0.0.7:4455/": { message: "Hello", connected: true, arrived: ["Hello"], until: 1 },
  "10.0.0.7:9000": { message: "Hello", connected: true, odd: "2 bytes, not text", arrived: [], until: 1 },
  "10.0.0.7:4455": { message: "Hello", connected: false, lost: "Nobody answers", arrived: [], until: 0 },
};

export default { ...node, execute: ({ address, message }: { readonly address: string; readonly message: unknown }) => ({ said: message, ...states[address] }) };
