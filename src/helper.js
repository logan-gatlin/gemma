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

  return ({ name, program, alone, missing, broken, tries = Infinity, blank, awake = () => true }) => {
    const readers = new Map();
    let turns = 0;

    function open(reader) {
      Object.assign(reader, { turn: ++turns, greeted: false, rest: "", text: new TextDecoder() });
      const files = [];
      try {
        files.push(sharing.hidden(), sharing.hidden());
        const [said, ring] = files, child = Bun.spawn([program], { stdio: ["ignore", "ignore", said, "pipe", ring] });
        child.unref();
        Object.assign(reader, { child, said, ring, pipe: child.stdio[3] });
        tell(reader, { open: reader.what });
      } catch (error) {
        files.forEach(file => closeSync(file));
        Object.assign(reader, { error: files.length < 2 ? error.message : alone, until: Infinity });
      }
    }

    function end({ child, said, pipe }) {
      child.kill("SIGKILL");
      closeSync(pipe);
      closeSync(said);
    }

    function clear(reader) {
      if (reader.ring !== undefined) closeSync(reader.ring);
      return Object.assign(reader, { child: undefined, said: undefined, pipe: undefined, ring: undefined, error: null, until: 0, ...blank() });
    }

    function close(reader) {
      if (reader.pipe !== undefined) {
        tell(reader, { close: null });
        const { child, said, pipe } = reader;
        setTimeout(end, AGAIN, { child, said, pipe }).unref();
      }
      clear(reader);
    }

    function crash(reader) {
      const { greeted, said } = reader, words = lastWords(said), crashes = ++reader.crashes;
      end(reader);
      clear(reader);
      if (!greeted && /librar/i.test(words)) Object.assign(reader, { error: missing, until: Infinity });
      else if (crashes > 1) Object.assign(reader, { error: words ? `${broken} (${words})` : broken, until: crashes < tries ? wall() + AGAIN : Infinity });
      return reader.error ? [{ error: reader.error }] : [];
    }

    function tell(reader, order) {
      if (reader.pipe === undefined) return;
      const bytes = Buffer.from(JSON.stringify({ [name]: reader.turn, ...order }) + "\n"), late = wall() + PATIENCE;
      for (let at = 0; at < bytes.length;) {
        try {
          at += writeSync(reader.pipe, bytes, at);
        } catch (error) {
          if (error.code !== "EAGAIN") return;
          if (wall() > late) return reader.child.kill("SIGKILL");
          pause();
        }
      }
    }

    function listen(reader) {
      for (;;) {
        let count = 0;
        try {
          count = readSync(reader.pipe, letter);
        } catch (error) {
          if (error.code === "EAGAIN") break;
        }
        if (!count) return crash(reader);
        reader.greeted = true;
        reader.rest += reader.text.decode(letter.subarray(0, count), { stream: true });
      }
      const lines = reader.rest.split("\n");
      reader.rest = lines.pop();
      return lines.map(line => JSON.parse(line));
    }

    function wake(reader) {
      if (reader.pipe === undefined && awake() && wall() >= reader.until) open(reader);
    }

    function hear() {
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

    return { readers, close, tell, hear, load, use, flush, reset, pause };
  };
};
