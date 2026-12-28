import type { Given, Media, Values } from "./types.ts";

export type Gift = readonly [id: string, to: readonly string[], heard: boolean, owner: string, clear: boolean];
interface Load { readonly owner: string; readonly order: number; readonly value: unknown; readonly to: ReadonlySet<string>; bytes?: Uint8Array }
interface Surroundings extends Pick<Media, "pack" | "unpack">, Pick<Values, "sameValue">, Pick<Given, "serialize" | "deserialize" | "troubleOf"> {}

export default (api: Surroundings) => {
  "use strict";
  const { pack, unpack, sameValue, serialize, deserialize, troubleOf } = api;
  const given = new Map<string, Load>(), sounds: [Gift, Uint8Array][] = [];
  let waits = new Map<string, Load>(), loading: typeof waits | undefined;

  const session = performance.timeOrigin;
  let serial = 0;
  const received = new Map<string, { session: number; current: number; sound: number }>();

  const alike = (a: Load, b: Load) => a.to.size === b.to.size && a.to.isSubsetOf(b.to) && sameValue(a.value, b.value);

  function packed(root: unknown, order: number, update = true) {
    const { value, media } = pack(root);
    return new Uint8Array(serialize({ value, media, order, session, update }));
  }

  function load() {
    loading ??= waits.size ? waits : undefined;
    if (loading === waits) waits = new Map();
    if (!loading) return [];
    try {
      for (const item of loading.values()) item.bytes ??= packed(item.value, item.order);
    } catch (error) {
      if (troubleOf(error).passing !== "late") loading = undefined;
      return [];
    }
    const loads = loading.entries().map(([id, { to, bytes, owner, value }]): [Gift, Uint8Array] => [[id, [...to], false, owner, value === null && id.startsWith('["channel",')], bytes!]).toArray();
    loading = undefined;
    return loads;
  }

  return {
    give(id: string, value: unknown, to: ReadonlySet<string>, heard: boolean, owner: string) {
      const item = { value, to, owner, order: ++serial }, last = given.get(id);
      if (heard) sounds.push([[id, [...to], true, owner, false], packed(value, item.order)]);
      else if (last && alike(last, item)) return;
      else waits.set(id, item);
      if (value === null && id.startsWith('["channel",')) given.delete(id);
      else given.set(id, item);
    },
    take() {
      const loads = [...load(), ...sounds.splice(0)];
      return { gifts: loads.length ? loads.map(([gift]) => gift) : undefined, blocks: loads.map(([, bytes]) => bytes) };
    },
    owes: () => !!loading || waits.size > 0,
    opened(bytes: Uint8Array) {
      const data = deserialize(bytes) as Parameters<typeof unpack>[0] & { order: number; session: number; update: boolean };
      return { value: unpack(data).value, order: data.order, session: data.session, update: data.update };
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
      waits.set(id, { owner: last.owner, to: last.to, order: ++serial, value: null });
    },
    keep(ids: ReadonlySet<string>) {
      for (const loads of [given, waits, loading]) {
        if (loads) for (const id of loads.keys()) if (!ids.has(id)) loads.delete(id);
      }
      for (let i = sounds.length - 1; i >= 0; i--) if (!ids.has(sounds[i][0][0])) sounds.splice(i, 1);
    },
    renew() { given.clear(); },
    reset() {
      received.clear();
      given.clear();
      waits.clear();
      sounds.length = 0;
      loading = undefined;
    },
  };
};
