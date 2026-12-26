export default (api) => {
  "use strict";
  const { sharing, texture, wall, office } = api;
  const ROW = 8192, KEPT = 3000, AGAIN = 1000, PATIENCE = 500;
  const channels = new Map();
  let desk, count = 0, left = false;

  const pause = () => desk?.pause(PATIENCE);

  function gather() {
    for (const [id, lines, words] of desk?.news() ?? []) {
      const channel = channels.get(id);
      left ||= !id;
      if (lines) channel?.lines.push(...lines);
      else if (channel) Object.assign(channel, { over: true, words });
    }
  }

  function start(program, words = [], options = {}) {
    if (program) desk ??= office();
    if (!desk?.has(program)) throw Object.assign(Error("This program is missing: " + program), { alone: true });
    const ring = sharing.lend(), channel = { id: ++count, ring, lines: [], words: "", over: false };
    channels.set(channel.id, channel);
    desk.post("open", channel.id, [program, ...words, ring.path], options);
    return channel;
  }

  function tell({ id }, order, ...bytes) {
    desk.post("tell", id, JSON.stringify(order) + "\n", ...bytes);
  }

  function hear(channel) {
    gather();
    const lines = channel.lines.splice(0);
    return channel.over && !lines.length ? null : lines.map(line => JSON.parse(line));
  }

  function shut({ id, ring }) {
    desk.post("close", id);
    channels.delete(id);
    sharing.drop(ring);
  }

  function leave() {
    if (!desk) return;
    desk.post("leave");
    for (const late = wall() + PATIENCE; !left && wall() < late; gather()) pause();
  }

  const makeReaders = ({ name, program, alone, missing, broken, tries = Infinity, blank, awake = () => true }) => {
    const readers = new Map();
    let turns = 0;

    function open(reader) {
      Object.assign(reader, { turn: ++turns, greeted: false });
      try {
        reader.channel = start(program);
        order(reader, { open: reader.what });
      } catch (error) {
        Object.assign(reader, { error: error.alone ? alone : error.message, until: Infinity });
      }
    }

    function clear(reader) {
      const { channel } = reader;
      Object.assign(reader, { channel: undefined, error: null, until: 0, ...blank(reader) });
      if (channel) shut(channel);
      return reader;
    }

    function close(reader) {
      order(reader, { close: null });
      clear(reader);
    }

    function crash(reader) {
      const { greeted, channel: { words } } = reader, crashes = ++reader.crashes;
      clear(reader);
      if (!greeted && /librar/i.test(words)) Object.assign(reader, { error: missing, until: Infinity });
      else if (crashes > 1) Object.assign(reader, { error: words ? `${broken} (${words})` : broken, until: crashes < tries ? wall() + AGAIN : Infinity });
      return reader.error ? [{ error: reader.error }] : [];
    }

    function order(reader, words) {
      if (reader.channel) tell(reader.channel, { [name]: reader.turn, ...words });
    }

    function listen(reader) {
      const lines = hear(reader.channel);
      if (!lines) return crash(reader);
      reader.greeted ||= lines.length > 0;
      return lines;
    }

    function wake(reader) {
      if (!reader.channel && awake() && wall() >= reader.until) open(reader);
    }

    function hearAll() {
      const news = [];
      for (const reader of readers.values()) {
        wake(reader);
        if (reader.channel) for (const line of listen(reader)) {
          if (line.size) reader.size = line.size;
          news.push([reader, line]);
        }
      }
      return news;
    }

    function load({ channel, size }, slot = 0) {
      const data = sharing.read({ file: channel.ring.file, at: slot * size, size });
      if (!data) throw "This picture is gone";
      return texture(ROW, size / ROW, data);
    }

    function use(key, id, what) {
      let reader = readers.get(key);
      if (!reader) readers.set(key, reader = clear({ what, users: new Map(), crashes: 0 }));
      reader.users.set(id, wall());
      wake(reader);
      return reader;
    }

    function flush(ranAt) {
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

    return { readers, close, tell: order, hear: hearAll, load, use, flush, reset, pause };
  };

  return { makeReaders, channel: { open: start, tell, hear, shut, leave } };
};
