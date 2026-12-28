import type { Picture } from "../libraries/core/index.ts";
import type { Office, Sharing } from "./types.ts";

export interface Channel { readonly id: number; readonly ring: ReturnType<Sharing["lend"]>; readonly lines: string[]; words: string; over: boolean }
export interface Line { readonly size?: number; readonly error?: string }
export interface Reader<W> { what: W; users: Map<string, number>; crashes: number; turn: number; greeted: boolean; size: number; channel: Channel | null; error: string | null; until: number }
interface Program<X> {
  readonly name: string; readonly program: string; readonly alone: string; readonly missing: string; readonly broken: string; readonly tries?: number;
  blank(reader: Partial<X>): X; awake?(): boolean;
}

export default (api: { readonly sharing: Sharing; readonly office: (name?: string) => Office; texture(width: number, height: number, data: Uint8Array): Picture; wall(): number; need(act: () => void): void }) => {
  "use strict";
  const { sharing, texture, wall, office, need } = api;
  const ROW = 8192, KEPT = 3000, AGAIN = 1000, PATIENCE = 500;
  const channels = new Map<number, Channel>();
  let desk: Office | undefined, count = 0, left = false;

  const pause = () => desk?.pause(PATIENCE);

  function gather() {
    type Reply = [id: number, lines: readonly string[] | null, words?: string] | ["left", null];
    for (const [id, lines, words] of desk?.news<Reply>() ?? []) {
      if (id === "left") {
        left = true;
        continue;
      }
      const channel = channels.get(id);
      if (lines) channel?.lines.push(...lines);
      else if (channel) Object.assign(channel, { over: true, words });
    }
  }

  function start(program: string, words: readonly string[] = [], options: { readonly finish?: boolean } = {}): Channel {
    if (program) desk ??= office();
    if (!desk?.has(program)) throw Object.assign(Error("This program is missing: " + program), { alone: true });
    const ring = sharing.lend(), channel = { id: ++count, ring, lines: [], words: "", over: false };
    channels.set(channel.id, channel);
    desk.post("open", channel.id, [program, ...words, ring.path], options);
    return channel;
  }

  function tell({ id }: Channel, order: object, ...bytes: readonly Uint8Array[]) {
    desk?.post("tell", id, JSON.stringify(order) + "\n", ...bytes);
  }

  function hear<L>(channel: Channel): L[] | null {
    gather();
    const lines = channel.lines.splice(0);
    return channel.over && !lines.length ? null : lines.map(line => JSON.parse(line));
  }

  function shut({ id, ring }: Channel) {
    desk?.post("close", id);
    channels.delete(id);
    sharing.drop(ring);
  }

  function end({ id }: Channel) { desk?.post("end", id); }
  function stop({ id }: Channel) { desk?.post("stop", id); }

  async function leave() {
    if (!desk) return;
    desk.post("leave");
    while (!left) {
      await Bun.sleep(1);
      gather();
    }
  }

  const makeReaders = <W, X extends object, L extends Line>({ name, program, alone, missing, broken, tries = Infinity, blank, awake = () => true }: Program<X>) => {
    type Read = Reader<W> & X;
    const readers = new Map<string, Read>(), refusals: (readonly [reader: Read, line: L])[] = [];
    let turns = 0;

    function open(reader: Read) {
      Object.assign(reader, { turn: ++turns, greeted: false });
      try {
        reader.channel = start(program);
        order(reader, { open: reader.what });
      } catch (error) {
        const { alone: bare, message } = error as Error & { readonly alone?: boolean };
        Object.assign(reader, { error: bare ? alone : message, until: Infinity });
      }
    }

    function clear(reader: Reader<W> & Partial<X>): Read {
      const { channel } = reader, clean = Object.assign(reader, { channel: null, error: null, until: 0, ...blank(reader) });
      if (channel) shut(channel);
      return clean;
    }

    function close(reader: Read) {
      order(reader, { close: null });
      clear(reader);
    }

    function crash(reader: Read, { words }: Channel) {
      const { greeted } = reader, crashes = ++reader.crashes;
      clear(reader);
      if (!greeted && /librar/i.test(words)) Object.assign(reader, { error: missing, until: Infinity });
      else if (crashes > 1) Object.assign(reader, { error: words ? `${broken} (${words})` : broken, until: crashes < tries ? wall() + AGAIN : Infinity });
      return (reader.error ? [{ error: reader.error }] : []) as L[];
    }

    function order({ channel, turn }: Read, words: object) {
      if (channel) tell(channel, { [name]: turn, ...words });
    }

    function listen(reader: Read, channel: Channel) {
      const lines = hear<L>(channel);
      if (!lines) return crash(reader, channel);
      reader.greeted ||= lines.length > 0;
      return lines;
    }

    function wake(reader: Read) {
      if (!reader.channel && awake() && wall() >= reader.until) open(reader);
    }

    function hearAll() {
      const news = refusals.splice(0);
      for (const reader of readers.values()) {
        wake(reader);
        if (reader.channel) for (const line of listen(reader, reader.channel)) {
          if (line.size) reader.size = line.size;
          news.push([reader, line]);
        }
      }
      return news;
    }

    function load({ channel, size }: Read, slot = 0) {
      const data = channel && sharing.read({ file: channel.ring.file, at: slot * size, size }, name === "live");
      if (!data) throw "This picture is gone";
      return texture(ROW, size / ROW, data);
    }

    function use(key: string, id: string, what: W, immediate = false) {
      const own = readers.get(key) ?? clear({ what, users: new Map(), crashes: 0, turn: 0, greeted: false, size: 0, channel: null, error: null, until: 0 } as Reader<W> & Partial<X>);
      function act() {
        const reader = readers.get(key) ?? own, { error } = reader;
        readers.set(key, reader);
        reader.users.set(id, wall());
        wake(reader);
        if (reader.error && !error) refusals.push([reader, { error: reader.error } as L]);
      }
      if (immediate) act(); else need(act);
      return readers.get(key) ?? own;
    }

    function flush(ranAt: (id: string) => number | undefined) {
      for (const [key, reader] of readers) {
        for (const [id, used] of reader.users) {
          const ran = ranAt(id);
          if (ran === undefined || ran > used && wall() - used >= KEPT) reader.users.delete(id);
        }
        if (reader.users.size) continue;
        close(reader);
        readers.delete(key);
      }
    }

    function reset() {
      readers.values().forEach(close);
      readers.clear();
    }

    return { readers, close, tell: order, hear: hearAll, load, use, flush, reset, pause, refused: () => refusals.length };
  };

  return { makeReaders, channel: { open: start, tell, hear, shut, stop, end, leave } };
};
