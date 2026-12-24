export default (api) => {
  "use strict";
  const { sharing, clocks, trace, seen, news, enlist, flush } = api;
  const { closeSync } = process.getBuiltinModule("node:fs");
  const HEAD = 64, BLACK = 3, LAST = 2 ** 29 - 1, SOON = 2, LONG = 64;
  const all = new Map(), left = new Set();
  let timer, moved = 0;

  function open({ width, height }) {
    const size = 4 * width * height;
    return { ...sharing.make(HEAD + 3 * size), width, height, size, newest: 0, asked: -1, given: undefined, made: null, flight: null, fault: null };
  }

  function close(id) {
    left.add(all.get(id));
    all.delete(id);
  }

  function leave() {
    for (const page of left) if (!page.flight || page.flight.ticket.done()) {
      closeSync(page.file);
      left.delete(page);
    }
  }

  function arrange(wanted) {
    const files = {};
    for (const [id, { width, height }] of all) if (wanted[id]?.width !== width || wanted[id].height !== height) close(id);
    for (const id in wanted) if (!all.has(id)) {
      all.set(id, open(wanted[id]));
      files[id] = all.get(id).path;
    }
    show();
    return files;
  }

  const following = ({ newest }, place) => 4 * ((newest >> 2) % LAST + 1) + place;

  function settle(page, newest, { image, asked }, fault = null) {
    if (page.fault !== fault) news();
    if (page.newest !== newest) Object.assign(page, { newest, asked });
    Object.assign(page, { given: image, fault, made: null });
    moved = clocks.wall();
  }

  function blacken(page, about) {
    const newest = (page.newest & 3) === BLACK ? page.newest : following(page, BLACK);
    if (newest !== page.newest) sharing.write({ file: page.file, at: 4, size: 4 }, Int32Array.of(newest));
    settle(page, newest, about);
  }

  function attempt(page, about, run) {
    try {
      run();
    } catch (error) {
      if (!error?.passing) settle(page, page.newest, about, trace(error));
    }
  }

  function land(page) {
    const { flight } = page;
    if (!flight.ticket.done()) return;
    page.flight = null;
    attempt(page, flight, () => { if (flight.ticket.take(false)) settle(page, flight.newest, flight); });
  }

  function begin(page, { fit, image }) {
    const { file, width, height, size } = page, [asked, , read] = new Int32Array(sharing.read({ file, at: 0, size: 12 }).buffer);
    if (asked === page.asked) return;
    const about = { image, asked };
    if (!image) return blacken(page, about);
    attempt(page, about, () => {
      if (page.made?.image !== image) {
        page.made = { image, remote: fit(image, [width, height]) };
        enlist(page.made.remote.desk);
      }
      const place = [0, 1, 2].find(n => n !== (page.newest & 3) && n !== read - 1), newest = following(page, place);
      const ticket = page.made.remote.glance(width, height, false, { format: "rgbx8", place: () => ({ file, at: HEAD + place * size, size, last: { at: 4, value: newest } }) });
      if (ticket) page.flight = { ...about, newest, ticket };
    });
  }

  function show() {
    clearTimeout(timer);
    let waits = false, begun = false;
    for (const [id, page] of all) {
      if (page.flight) land(page);
      const now = seen(id), behind = now && now.image !== page.given;
      if (!now && page.fault) settle(page, page.newest, {});
      if (behind && !page.flight) {
        begin(page, now);
        begun ||= !!page.flight;
      }
      waits ||= !!page.flight || behind && now.image !== page.given;
    }
    leave();
    if (begun) flush();
    if (waits || left.size) timer = setTimeout(show, Math.min(LONG, Math.max(SOON, (clocks.wall() - moved) / 8)));
  }

  return { arrange, show, ids: () => all.keys(), fault: id => all.get(id)?.fault };
};
