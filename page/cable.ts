import { largest } from "../src/parcel.ts";
import type { Gift } from "../src/ferry.ts";

const encoder = new TextEncoder(), decoder = new TextDecoder();

export function arrivals(batch: ArrayBuffer) {
  const length = new DataView(batch).getUint32(0, true);
  const entries = JSON.parse(decoder.decode(new Uint8Array(batch, 4, length))) as [string, boolean, number, number, number][];
  let start = Math.ceil((4 + length) / 8) * 8;
  const blocks = entries.map(([, , , , size]) => {
    const data = new Uint8Array(batch, start, size);
    start += size;
    return data;
  });
  return ["arrive", entries.map(([id, heard, generation, order]) => [id, heard, generation, order] as const), blocks] as const;
}

type Packet = readonly [Gift, Uint8Array];

export function batch(header: unknown, blocks: readonly Uint8Array[]) {
  const head = encoder.encode(JSON.stringify(header));
  let at = Math.ceil((4 + head.length) / 8) * 8;
  const bytes = new Uint8Array(at + blocks.reduce((sum, block) => sum + block.length, 0));
  new DataView(bytes.buffer).setUint32(0, head.length, true);
  bytes.set(head, 4);
  for (const block of blocks) {
    bytes.set(block, at);
    at += block.length;
  }
  return bytes.buffer;
}

export function cable(send: (bytes: ArrayBuffer) => void) {
  const latest = new Map<string, Packet>(), sounds: Packet[] = [];
  let waiting = false, active = false;
  function flush() {
    if (!active || waiting || !latest.size && !sounds.length) return;
    const packets = sounds.splice(0);
    let size = packets.reduce((n, [, data]) => n + data.length, 0);
    for (const [id, packet] of latest) {
      if (packets.length && (size + packet[1].length > largest || packets.length >= 4096)) break;
      size += packet[1].length;
      packets.push(packet);
      latest.delete(id);
    }
    waiting = true;
    send(batch(packets.map(([gift, bytes]) => [gift, bytes.length]), packets.map(([, bytes]) => bytes)));
  }
  return {
    give(gifts: readonly Gift[], blocks: readonly Uint8Array[]) {
      if (!active) return;
      gifts.forEach((gift, i) => {
        if (gift[2]) sounds.push([gift, blocks[i]]);
        else latest.set(gift[0], [gift, blocks[i]]);
      });
      if (sounds.length > 128) sounds.splice(0, sounds.length - 128);
      flush();
    },
    received() { waiting = false; flush(); },
    lead(on: boolean) {
      latest.clear();
      sounds.length = 0;
      active = on;
    },
  };
}
