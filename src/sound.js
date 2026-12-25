export default (api) => {
  "use strict";
  const { fail, freezeTree, resolve, wall, useDevice } = api;
  const kinds = {
    clip: { fixed: { file: "string" }, numbers: ["position"] },
    tone: { fixed: { tone: ["sine", "triangle", "saw", "square"] }, numbers: ["frequency"] },
    noise: { numbers: [] },
    input: { fixed: { device: "string" }, numbers: [] },
    mix: { many: true, numbers: null },
    product: { many: true, numbers: [] },
    filter: { fixed: { pass: ["low", "high", "band", "notch"] }, one: true, numbers: ["frequency", "resonance"] },
    echo: { one: true, numbers: ["time", "feedback"] },
    room: { one: true, numbers: ["size", "duration"] },
    pan: { one: true, numbers: ["position"] },
  };
  const HELD = 1 << 13, KEPT = 3000;
  const inside = new WeakMap(), voices = new Map(), taps = new Map();
  const files = new Map(), users = new Map(), asked = new Map();
  const trail = [];
  let owner, count = 0, serial = 0, made = 0, afresh = true;
  let playing = new Map(), heard = [], tapped = [], loose = false, turned = new Set();

  const isSound = value => inside.has(value);

  function enter(id) {
    owner = id;
    trail.length = 0;
  }
  function spot(depth, place) {
    trail[depth] = place;
    if (trail.length > depth + 1) trail.length = depth + 1;
    return trail;
  }
  function begin() { count = 0; }
  const place = () => owner === undefined ? undefined : [owner, ...trail];

  function listOf(value, path) {
    if (value === undefined) fail(path, "expected a sound");
    return (Array.isArray(value) ? value : [value]).map(sound => sound === null ? null : inside.get(sound) ?? fail(path, "expected a sound"));
  }

  function numberOf(value, path) {
    if (value !== null && !Number.isFinite(value)) fail(path, "expected a finite number or null");
    return value;
  }

  function open(path) {
    if (typeof path !== "string" || !path.trim()) fail("openSound", "expected the path of a file");
    if (owner === undefined) fail("openSound", "only execute can open a sound, and not in the background");
    const file = resolve(path), known = files.get(file);
    if (!users.has(file)) users.set(file, new Map());
    users.get(file).set(owner, wall());
    if (!known) asked.set(file, true);
    if (known?.error) throw `${known.error}: ${path}`;
    return known ?? null;
  }

  function learn(news) {
    const touched = new Set();
    for (const { file, ...facts } of news) {
      if (!users.has(file)) continue;
      asked.delete(file);
      files.set(file, freezeTree(facts));
      for (const id of users.get(file).keys()) touched.add(id);
    }
    return touched;
  }

  function flush(ranAt) {
    for (const [file, by] of users) {
      for (const [id, used] of by) {
        const ran = ranAt(id);
        if (ran === undefined || ran > used && wall() - used >= KEPT) by.delete(id);
      }
      if (by.size) continue;
      users.delete(file);
      files.delete(file);
      asked.set(file, false);
    }
  }

  function wants() {
    const paths = [...asked];
    asked.clear();
    return paths;
  }

  function move(place) {
    for (const known of [files, users]) {
      const entries = [...known];
      known.clear();
      for (const [file, value] of entries) known.set(place(file), value);
    }
    const paths = wants();
    for (const [file, wanted] of paths) asked.set(place(file), wanted);
    for (const { fixed } of voices.values()) if (fixed.file) fixed.file = place(fixed.file);
  }

  const follows = () => files.size > 0;

  const opening = () => users.keys().reduce((count, file) => count + (files.get(file)?.whole ? 0 : 1), 0);

  function create(kind, { from, levels, key: name, loop, ...rest } = {}) {
    if (owner === undefined) fail("sound", "only execute can make a sound, and not in the background");
    const rules = kinds[kind] ?? fail("sound", "unknown kind " + kind);
    if (kind === "input") useDevice();
    const path = "sound." + kind, fixed = { kind };
    if (loop !== undefined && (kind !== "clip" || typeof loop !== "boolean")) fail(path + ".loop", "expected a boolean, and only for a clip");
    if (levels !== undefined && (kind !== "mix" || !Array.isArray(levels))) fail(path + ".levels", "expected a list, and only for a mix");
    if (name !== undefined && typeof name !== "string") fail(path + ".key", "expected a string");
    for (const [name, rule] of Object.entries(rules.fixed ?? {})) {
      const value = rest[name];
      if (Array.isArray(rule) ? !rule.includes(value) : typeof value !== rule)
        fail(path + "." + name, "expected " + (Array.isArray(rule) ? rule.join(", ") : "a " + rule));
      fixed[name] = value;
    }
    if (kind === "clip") {
      fixed.file = resolve(fixed.file);
      fixed.turn = files.get(fixed.file)?.turn ?? 0;
    }
    const given = rules.one || rules.many ? listOf(from, path + ".from") : [], sources = given.filter(Boolean);
    if (rules.one && sources.length !== 1) return null;
    const numbers = rules.numbers?.map(name => numberOf(rest[name], path + "." + name)) ??
      given.flatMap((source, i) => source ? [numberOf(levels?.[i] ?? 1, path + ".levels")] : []);
    for (const name of Object.keys(rest))
      if (!(name in fixed) && !rules.numbers?.includes(name)) fail(path, "unexpected " + name);

    const key = JSON.stringify([owner, trail, name ?? count++]);
    let voice = voices.get(key);
    if (voice?.fixed.kind !== kind) {
      voice = { key, fixed: {}, sources: [], numbers: [], handle: Object.freeze({ sound: kind, voice: ++made }) };
      inside.set(voice.handle, voice);
      voices.set(key, voice);
    }
    if (kind === "echo") {
      const longest = 2 ** Math.ceil(Math.log2(Math.max(1, numbers[0] ?? 0)));
      fixed.longest = Math.max(longest, voice.fixed.longest ?? 0);
    }
    voice.fresh = true;
    const same = Object.keys(fixed).every(name => fixed[name] === voice.fixed[name]) &&
      sources.length === voice.sources.length && sources.every((source, i) => source === voice.sources[i]);
    if (!same) {
      Object.assign(voice, { fixed, sources, changed: true });
      loose = true;
    }
    Object.assign(voice, { numbers, loop });
    if (voice.number !== undefined) turned.add(voice);
    return voice.handle;
  }

  function describe(sound) {
    const { fixed: { kind, turn: _, longest: __, ...about }, sources, numbers, loop } = inside.get(sound) ?? fail("describeSound", "expected a sound");
    const rules = kinds[kind];
    return {
      kind, ...about,
      ...rules.numbers ? Object.fromEntries(rules.numbers.map((name, i) => [name, numbers[i]])) : { levels: numbers },
      ...(rules.one || rules.many) && { from: sources.map(source => describe(source.handle)) },
      ...kind === "clip" && { loop: loop ?? null, seconds: files.get(about.file)?.seconds ?? null },
    };
  }

  function gather(value, into = []) {
    if (Array.isArray(value)) for (const item of value) gather(item, into);
    else if (isSound(value)) into.push(inside.get(value));
    return into;
  }

  const sameList = (a, b) => a.length === b.length && a.every((item, i) => item === b[i]);

  function reach(roots) {
    const found = new Set(), stack = [...roots];
    while (stack.length) {
      const voice = stack.pop();
      if (found.has(voice)) continue;
      found.add(voice);
      stack.push(...voice.sources);
    }
    return found;
  }

  function group(places) {
    const devices = {};
    for (const [device, voice] of places) (devices[device] ??= []).push(voice.number);
    return devices;
  }

  function collect(tick, played) {
    const now = played.flatMap(({ sound, device }) => gather(sound).map(voice => [device ?? "", voice]));
    for (const [voice, tap] of taps) if (tap.until < tick) taps.delete(voice);
    const ears = [...taps.keys()];
    const heardMoved = now.length !== heard.length || now.some(([device, voice], i) => device !== heard[i][0] || voice !== heard[i][1]);
    const moved = heardMoved || !sameList(ears, tapped);
    if (!moved && !playing.size) return null;
    const beat = { tick, afresh };
    afresh = false;
    if (moved || loose) {
      const next = reach([...now.map(([, voice]) => voice), ...ears]), set = [], drop = [];
      for (const [voice, number] of playing) {
        if (next.has(voice)) continue;
        drop.push(number);
        voice.number = undefined;
        turned.delete(voice);
      }
      const fresh = [...next].filter(voice => voice.number === undefined);
      for (const voice of fresh) {
        voice.number = ++serial;
        voices.set(voice.key, voice);
      }
      for (const voice of next) {
        if (!voice.changed && playing.has(voice)) continue;
        const { fixed: { ...about }, sources, numbers } = voice;
        if (kinds[about.kind].one || kinds[about.kind].many) about.from = sources.map(source => source.number);
        set.push([voice.number, about, numbers]);
        voice.sent = numbers;
        voice.changed = false;
        turned.delete(voice);
      }
      playing = new Map([...next].map(voice => [voice, voice.number]));
      if (set.length) beat.set = set;
      if (drop.length) beat.drop = drop;
      if (heardMoved || drop.length || fresh.length) beat.heard = group(now);
      if (!sameList(ears, tapped) || drop.length || fresh.length) beat.tapped = ears.map(voice => voice.number);
      [heard, tapped, loose] = [now, ears, false];
      for (const [key, voice] of voices) if (!voice.fresh && voice.number === undefined) voices.delete(key);
      for (const voice of voices.values()) voice.fresh = false;
    }
    const turn = [];
    for (const voice of turned) {
      voice.numbers.forEach((number, i) => { if (number !== voice.sent[i]) turn.push([voice.number, i, number]); });
      voice.sent = voice.numbers;
    }
    turned.clear();
    if (turn.length) beat.turn = turn;
    return beat;
  }

  function listen(sound, tick) {
    if (sound === null) return null;
    const voice = inside.get(sound) ?? fail("listen", "expected a sound");
    let tap = taps.get(voice);
    if (!tap) taps.set(voice, tap = { voice, ring: new Float32Array(4 * HELD), at: 0, rate: 0 });
    tap.until = tick + 1;
    return tap.heard ??= Object.freeze({ rate: tap.rate, samples: tap.ring.subarray(tap.at, tap.at + 2 * HELD) });
  }

  function record(sound, tick, key, hear) {
    listen(sound, tick);
    (taps.get(inside.get(sound)).users ??= new Map()).set(key, hear);
  }

  function receive(rate, numbers, blocks) {
    if (!numbers?.length) return;
    const byNumber = new Map(taps.values().map(tap => [tap.voice.number, tap]));
    numbers.forEach((number, i) => {
      const tap = byNumber.get(number);
      if (!tap) return;
      const block = blocks[i], news = new Float32Array(block.buffer, block.byteOffset, block.byteLength / 4).slice(-2 * HELD);
      tap.users?.forEach((hear, key) => hear(rate, block) || tap.users.delete(key));
      [tap.rate, tap.heard] = [rate, undefined];
      const { ring } = tap;
      for (const sample of news) {
        ring[tap.at] = ring[tap.at + 2 * HELD] = sample;
        tap.at = (tap.at + 1) % (2 * HELD);
      }
    });
  }

  function reset() {
    voices.clear();
    taps.clear();
    loose = true;
  }

  return { isSound, enter, spot, place, begin, create, describe, open, learn, flush, wants, move, opening, follows, collect, listen, record, receive, reset, listens: () => taps.size > 0, leave() { owner = undefined; } };
};
