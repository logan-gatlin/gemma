import type { Given, Media, Values } from "./types.ts";

const RGBA = 0x476d7604, LINEAR = 0x476d7608;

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
  const pixels = new Map<string, { stamp: string; due: number; exact?: string }>();
  const stills = new Map<string, { item: Load; due: number }>();

  const session = 0;
  let serial = 0, thin: Quality = {};
  const received = new Map<string, { session: number; current: number; sound: number }>();

  const alike = (a: Load, b: Load) => a.to.size === b.to.size && a.to.isSubsetOf(b.to) && a.at === b.at && sameValue(a.value, b.value);

  function packed(id: string, item: Load, heard: boolean, quality: Quality = {}): Packet[] {
    const { value: root, order, to, owner } = item;
    const clear = root === null && id.startsWith('["channel",');
    const targets = [...to], moving = targets.filter(target => !heard && !item.exact && !!quality[id]?.[target]);
    const { value, media } = pack(root, { across: heard ? undefined : Number(!!moving.length) });
    const picture = !heard && media.some(part => "handle" in part && "texture" in part.handle);
    const about = { value, media, order, session, update: true, at: item.at };
    const exact = (destinations: string[]): Packet => [[id, destinations, heard, owner, clear, picture, 0], new Uint8Array(serialize(about))];
    const part = media.length === 1 && media[0];
    if (!picture || !moving.length && !pixels.has(id) || !part || !("handle" in part) || !("texture" in part.handle)
      || !(part.data instanceof Uint8Array || part.data instanceof Float16Array)
      || part.handle.texture.format !== (part.data instanceof Uint8Array ? "rgba8" : "rgba16f")
      || part.data.length !== 4 * part.handle.texture.width * part.handle.texture.height) {
      pixels.delete(id);
      return [exact(targets)];
    }
    const { width, height } = part.handle.texture, { data, ...rest } = part;
    const raw = new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    const stamp = `${width}/${height}/${data.BYTES_PER_ELEMENT}/${Bun.hash(raw)}`;
    const now = performance.now();
    let last = pixels.get(id);
    if (last?.stamp !== stamp) pixels.set(id, last = { stamp, due: now + 85 });
    if (!moving.length || now >= last.due) {
      const tag = String(Bun.hash(serialize([owner, targets, value, rest, item.at])));
      if (!item.exact && tag === last.exact) return [];
      const packet = exact(targets);
      last.exact = tag;
      return [packet];
    }
    const tail = new Uint8Array(serialize({ ...about, media: [rest] }));
    const bytes = new Uint8Array(12 + data.byteLength + tail.length);
    const header = new DataView(bytes.buffer);
    header.setUint32(0, data instanceof Uint8Array ? RGBA : LINEAR);
    header.setUint32(4, width, true);
    header.setUint32(8, height, true);
    bytes.set(raw, 12);
    bytes.set(tail, 12 + data.byteLength);
    if (given.get(id) === item) stills.set(id, { item, due: last.due });
    last.exact = undefined;
    const packets: Packet[] = [];
    if (moving.length < targets.length) packets.push(exact(targets.filter(target => !quality[id]?.[target])));
    packets.push([[id, moving, false, owner, clear, true, 0], bytes]);
    return packets;
  }

  function cancel(id: string, owner: string) {
    const batch = loading.get(owner);
    batch?.items.delete(id);
    batch?.ready.delete(id);
    pixels.delete(id);
    stills.delete(id);
  }

  return {
    thin(ids: Quality) { thin = ids; },
    retry(ids: readonly string[]) {
      for (const id of ids) {
        const item = given.get(id), last = pixels.get(id);
        if (last) last.exact = undefined;
        if (item && !waits.has(id) && !stills.has(id)) waits.set(id, { ...item, exact: true, order: ++serial });
      }
    },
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
      const header = bytes.length >= 12 ? new DataView(bytes.buffer, bytes.byteOffset, 12) : undefined;
      const kind = header?.getUint32(0);
      const end = header && (kind === RGBA || kind === LINEAR) ? 12 + bytes[3] * header.getUint32(4, true) * header.getUint32(8, true) : 0;
      const data = deserialize(bytes.subarray(end)) as Parameters<typeof unpack>[0] & { order: number; session: number; update: boolean; at?: number };
      if (end) {
        const pixels = bytes.subarray(12, end);
        const raw = kind === LINEAR && pixels.byteOffset % 2 ? Uint8Array.from(pixels) : pixels;
        Object.assign(data.media![0], { data: kind === RGBA ? pixels : new Float16Array(raw.buffer, raw.byteOffset, raw.byteLength / 2) });
      }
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
      for (const loads of [given, waits, stills, pixels]) {
        for (const id of loads.keys()) if (!ids.has(id)) loads.delete(id);
      }
      for (const { items, ready } of loading.values()) for (const loads of [items, ready]) {
        for (const id of loads.keys()) if (!ids.has(id)) loads.delete(id);
      }
      for (let i = sounds.length - 1; i >= 0; i--) if (!ids.has(sounds[i][0][0])) sounds.splice(i, 1);
    },
    renew() { given.clear(); pixels.clear(); },
    reset() {
      received.clear();
      given.clear();
      waits.clear();
      loading.clear();
      stills.clear();
      pixels.clear();
      sounds.length = 0;
    },
  };
};
