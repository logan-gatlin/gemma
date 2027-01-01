import type { Order } from "../src/types.ts";
import type { World } from "./world.ts";

type Snapshot = Extract<Order, readonly ["snapshot", ...unknown[]]>[1];
export interface Watch { watch: number; visible: string[]; inside: string[]; inspect: Snapshot["inspect"]; screen: Snapshot["view"] }
export interface Gesture { gesture: number; request: Order }
interface Report {
  errors: Record<string, string>;
  flowing?: string[];
  sample?: string;
  cards: { displays: Record<string, unknown>; used: Record<string, number[]>; parts: [number, unknown][]; prints: number[]; hands: [string, number, number][] };
}

export class Remote {
  pending?: Watch;
  waiting = false;
  fresh = true;
  state = "";
  flowing: { node: string; port: string }[] = [];
  hands = new Map<string, number>();
  released: number[] = [];

  watch(view?: Watch) {
    this.pending = view && (view.visible.length || view.inside.length || view.inspect) ? view : undefined;
    this.fresh = true;
    this.released.push(...this.hands.values());
    this.hands.clear();
  }

  draw(world: World) {
    if (this.waiting || !this.pending) return;
    const { watch, visible, inside, inspect, screen } = this.pending;
    const result = world.ask(["snapshot", { view: screen, checks: inside, visible, inspect, channels: [], released: this.released.splice(0), later: [], again: null, fresh: this.fresh }]) as string | { json: string; blocks: Uint8Array[] };
    const { errors, flowing, sample, cards: { displays, used, parts, prints, hands } } = JSON.parse(typeof result === "string" ? result : result.json) as Report;
    for (const [id, serial] of hands) {
      const old = this.hands.get(id);
      if (old !== undefined) this.released.push(old);
      this.hands.set(id, serial);
    }
    if (flowing) {
      this.flowing = [];
      for (let i = 0; i < flowing.length; i += 2) this.flowing.push({ node: flowing[i], port: flowing[i+1] });
    }
    const rows = Object.entries(displays).map(([id, display]) => [id, display, used[id] ?? []]);
    const state = { errors, flowing: this.flowing, sample: inspect && sample ? [inspect, sample] : null };
    const key = JSON.stringify(state);
    if (!rows.length && !this.fresh && this.state === key) return;
    this.state = key;
    this.fresh = false;
    const blocks = typeof result === "string" ? [] : result.blocks;
    const media = [...parts.map(([id, data]) => [id, data, []]), ...prints.map((id, i) => [id, null, [blocks[i].byteLength]])];
    const head = new TextEncoder().encode(JSON.stringify({ ...state, rows, media }));
    let at = 12 + head.length;
    const bytes = new Uint8Array(at + blocks.reduce((sum, block) => sum + block.byteLength, 0));
    const view = new DataView(bytes.buffer);
    view.setUint32(0, 0xffffffff, true);
    view.setUint32(4, watch, true);
    view.setUint32(8, head.length, true);
    bytes.set(head, 12);
    for (const block of blocks) {
      bytes.set(block, at);
      at += block.byteLength;
    }
    this.waiting = true;
    return bytes.buffer;
  }
}
