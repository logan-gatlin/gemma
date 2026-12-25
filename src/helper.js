export default (api) => {
  "use strict";
  const { sharing, texture, wall } = api;
  const { closeSync, fstatSync, readSync, writeSync } = process.getBuiltinModule("node:fs");
  const ROW = 8192, KEPT = 3000, AGAIN = 1000, PATIENCE = 500, LAST_WORDS = 4096;
  const nap = new Int32Array(new SharedArrayBuffer(4)), letter = new Uint8Array(65536);

  const pause = () => Atomics.wait(nap, 0, 0, 1);

  function lastWords(file) {
    const start = Math.max(0, fstatSync(file).size - LAST_WORDS), words = Buffer.alloc(LAST_WORDS);
    return words.toString("utf8", 0, readSync(file, words, 0, LAST_WORDS, start)).trim().split("\n").at(-1);
  }

  function start(program, words = [], options = {}) {
    const files = [];
    try {
      files.push(sharing.hidden(), sharing.hidden());
      const [said, ring] = files, child = Bun.spawn([program, ...words], { ...options, stdio: ["ignore", "ignore", said, "pipe", ring] });
      child.unref();
      return { child, said, ring, pipe: child.stdio[3], rest: "", text: new TextDecoder() };
    } catch (error) {
      files.forEach(file => closeSync(file));
      throw Object.assign(error, { alone: files.length === 2 });
    }
  }

  function post(pipe, bytes) {
    const late = wall() + PATIENCE;
    for (let at = 0; at < bytes.length;) {
      try {
        at += writeSync(pipe, bytes, at);
      } catch (error) {
        if (error.code !== "EAGAIN") return true;
        if (wall() > late) return false;
        pause();
      }
    }
    return true;
  }

  function hear(channel) {
    let over = false;
    while (!over) {
      let count = 0;
      try {
        count = readSync(channel.pipe, letter);
      } catch (error) {
        if (error.code === "EAGAIN") break;
      }
      if (count) channel.rest += channel.text.decode(letter.subarray(0, count), { stream: true });
      over = !count;
    }
    const lines = channel.rest.split("\n");
    channel.rest = lines.pop();
    return over && !lines.length ? null : lines.map(line => JSON.parse(line));
  }

  const makeReaders = ({ name, program, alone, missing, broken, tries = Infinity, blank, awake = () => true }) => {
    const readers = new Map();
    let turns = 0;

    function open(reader) {
      Object.assign(reader, { turn: ++turns, greeted: false });
      try {
        Object.assign(reader, start(program));
        tell(reader, { open: reader.what });
      } catch (error) {
        Object.assign(reader, { error: error.alone ? alone : error.message, until: Infinity });
      }
    }

    function end({ child, said, pipe }) {
      child.kill("SIGKILL");
      closeSync(pipe);
      closeSync(said);
    }

    function clear(reader) {
      const { ring } = reader;
      Object.assign(reader, { child: undefined, said: undefined, pipe: undefined, ring: undefined, error: null, until: 0, ...blank(reader) });
      if (ring !== undefined) closeSync(ring);
      return reader;
    }

    function close(reader) {
      tell(reader, { close: null });
      const { child, said, pipe } = reader;
      clear(reader);
      if (child) setTimeout(end, AGAIN, { child, said, pipe }).unref();
    }

    function crash(reader) {
      const { greeted, child, said, pipe } = reader, words = lastWords(said), crashes = ++reader.crashes;
      clear(reader);
      end({ child, said, pipe });
      if (!greeted && /librar/i.test(words)) Object.assign(reader, { error: missing, until: Infinity });
      else if (crashes > 1) Object.assign(reader, { error: words ? `${broken} (${words})` : broken, until: crashes < tries ? wall() + AGAIN : Infinity });
      return reader.error ? [{ error: reader.error }] : [];
    }

    function tell(reader, order) {
      if (reader.pipe === undefined) return;
      if (!post(reader.pipe, Buffer.from(JSON.stringify({ [name]: reader.turn, ...order }) + "\n"))) reader.child.kill("SIGKILL");
    }

    function listen(reader) {
      const lines = hear(reader);
      if (!lines) return crash(reader);
      reader.greeted ||= lines.length > 0;
      return lines;
    }

    function wake(reader) {
      if (reader.pipe === undefined && awake() && wall() >= reader.until) open(reader);
    }

    function hearAll() {
      const news = [];
      for (const reader of readers.values()) {
        wake(reader);
        if (reader.pipe !== undefined) for (const line of listen(reader)) {
          if (line.size) reader.size = line.size;
          news.push([reader, line]);
        }
      }
      return news;
    }

    function load({ ring: file, size }, slot = 0) {
      const data = sharing.read({ file, at: slot * size, size });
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

    return { readers, close, tell, hear: hearAll, load, use, flush, reset, pause };
  };

  return { makeReaders, channel: { open: start, post, hear, lastWords } };
};
