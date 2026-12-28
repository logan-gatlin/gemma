import type { Given, Media, Values } from "./types.ts";

export type Gift = readonly [id: string, to: readonly string[], heard: boolean, owner: string, clear: boolean, picture: boolean, waited: number];
interface Load { readonly exact?: boolean; readonly owner: string; readonly order: number; readonly value: unknown; readonly to: ReadonlySet<string>; readonly at?: number }
type Quality = Readonly<Record<string, Readonly<Record<string, number>>>>;
type Packet = [Gift, Uint8Array];
interface Batch { readonly quality: Quality; readonly items: Map<string, Load>; readonly since: number; readonly ready: Map<string, Packet[]> }
interface Surroundings extends Pick<Media, "pack" | "unpack">, Pick<Values, "sameValue">, Pick<Given, "serialize" | "deserialize" | "troubleOf"> {}

export default (api: Surroundings) => {
  "use strict";
  const { pack, unpack, sameValue, serialize, deserialize, troubleOf } = api;
  const given = new Map<string, Load>(), sounds: [Gift, Uint8Array][] = [];
  const waits = new Map<string, Load>(), loading = new Map<string, Batch>();
  const stills = new Map<string, { item: Load; due: number }>();

  const session = 0;
  let serial = 0, thin: Quality = {};
  const received = new Map<string, { session: number; current: number; sound: number }>();

  const alike = (a: Load, b: Load) => a.to.size === b.to.size && a.to.isSubsetOf(b.to) && sameValue(a.value, b.value);

  function packed(id: string, item: Load, heard: boolean, quality: Quality = {}): Packet[] {
    const { value: root, order, to, owner } = item;
    const clear = root === null && id.startsWith('["channel",');
    const routes = new Map<number, string[]>();
    for (const target of to) {
      const level = heard || item.exact ? 0 : quality[id]?.[target] ?? 0;
      const targets = routes.get(level) ?? [];
      targets.push(target);
      routes.set(level, targets);
    }
    const packets: Packet[] = [];
    for (const [level, targets] of routes) {
      const { value, media } = pack(root, { across: heard ? undefined : level });
      const picture = !heard && media.some(part => "handle" in part && "texture" in part.handle);
      const bytes = new Uint8Array(serialize({ value, media, order, session, update: true, at: item.at }));
      if (!picture) return [[[id, [...to], heard, owner, clear, false, 0], bytes]];
      if (level && given.get(id) === item && media.some(part => "blocks" in part && part.blocks)) {
        stills.set(id, { item, due: performance.now() + 160 });
      }
      packets.push([[id, targets, false, owner, clear, true, 0], bytes]);
    }
    return packets;
  }

  function cancel(id: string, owner: string) {
    const batch = loading.get(owner);
    batch?.items.delete(id);
    batch?.ready.delete(id);
    stills.delete(id);
  }

  return {
    thin(ids: Quality) { thin = ids; },
    give(id: string, value: unknown, to: ReadonlySet<string>, heard: boolean, owner: string, at?: number) {
      const item = { value, to, owner, at, order: ++serial }, last = given.get(id);
      if (heard) sounds.push(...packed(id, item, true));
      else if (last && alike(last, item)) return;
      else {
        stills.delete(id);
        if (value === null) cancel(id, owner);
        waits.set(id, item);
      }
      if (value === null && id.startsWith('["channel",')) given.delete(id);
      else given.set(id, item);
    },
    take() {
      const loads = sounds.splice(0), now = performance.now();
      for (const [id, { item, due }] of stills) if (due <= now) {
        if (given.get(id) === item) waits.set(id, { ...item, exact: true, order: ++serial });
        stills.delete(id);
      }
      const busy = new Set(loading.keys().filter(owner => now - loading.get(owner)!.since < 150));
      for (const [id, item] of waits) if (!busy.has(item.owner)) {
        let batch = loading.get(item.owner);
        if (!batch) loading.set(item.owner, batch = { quality: thin, items: new Map(), ready: new Map(), since: now });
        if (batch.items.has(id) || batch.ready.has(id)) continue;
        batch.items.set(id, item);
        waits.delete(id);
      }
      for (const [owner, { items, ready, since, quality }] of loading) {
        for (const [id, item] of items) {
          try {
            ready.set(id, packed(id, item, false, quality));
          } catch (error) {
            if (troubleOf(error).passing === "late") continue;
          }
          items.delete(id);
        }
        if (items.size && now - since < 150) continue;
        const waited = Math.min(150, Math.ceil(performance.now() - since));
        for (const packets of ready.values()) for (const [[id, to, heard, source, clear, picture], bytes] of packets) {
          loads.push([[id, to, heard, source, clear, picture, waited], bytes]);
        }
        ready.clear();
        if (!items.size) loading.delete(owner);
      }
      return { gifts: loads.length ? loads.map(([gift]) => gift) : undefined, blocks: loads.map(([, bytes]) => bytes) };
    },
    owes: () => waits.size > 0 || loading.size > 0 || stills.size > 0,
    opened(bytes: Uint8Array) {
      const data = deserialize(bytes) as Parameters<typeof unpack>[0] & { order: number; session: number; update: boolean; at?: number };
      return { value: unpack(data).value, order: data.order, session: data.session, update: data.update, at: data.at };
    },
    accept(id: string, heard: boolean, { order, session, update }: { order: number; session: number; update: boolean }) {
      let last = received.get(id);
      if (last && last.session > session) return { current: false, sound: false };
      if (!last || last.session !== session) received.set(id, last = { session, current: 0, sound: 0 });
      const current = update && order > last.current, sound = heard && order > last.sound;
      if (current) last.current = order;
      if (sound) last.sound = order;
      return { current, sound };
    },
    forget: (id: string) => received.delete(id),
    unsend(id: string) {
      const last = given.get(id);
      if (!last) return;
      given.delete(id);
      cancel(id, last.owner);
      waits.set(id, { owner: last.owner, to: last.to, order: ++serial, value: null });
    },
    keep(ids: ReadonlySet<string>) {
      for (const loads of [given, waits, stills]) {
        for (const id of loads.keys()) if (!ids.has(id)) loads.delete(id);
      }
      for (const { items, ready } of loading.values()) for (const loads of [items, ready]) {
        for (const id of loads.keys()) if (!ids.has(id)) loads.delete(id);
      }
      for (let i = sounds.length - 1; i >= 0; i--) if (!ids.has(sounds[i][0][0])) sounds.splice(i, 1);
    },
    renew() { given.clear(); },
    reset() {
      received.clear();
      given.clear();
      waits.clear();
      loading.clear();
      stills.clear();
      sounds.length = 0;
    },
  };
};
