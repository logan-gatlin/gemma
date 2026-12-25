export default (api) => {
  "use strict";
  const { sharing, seen, doors: { houses, leave, show } } = api;
  const HEAD = 64, BLACK = 3, LAST = 2 ** 29 - 1;
  const all = new Map();
  houses.push(() => Array.from(all, ([id, page]) => [page, seen(id)]));

  function open({ width, height }) {
    const size = Math.ceil(width / 64) * 256 * height;
    const page = { ...sharing.make(HEAD + 3 * size), width, height, size, newest: 0, asked: -1, given: undefined, made: null, flight: null, fault: null };
    return Object.assign(page, { take: image => take(page, image) });
  }

  function take(page, image) {
    const { file, size, newest: old } = page, [asked, , read] = new Int32Array(sharing.read({ file, at: 0, size: 12 }).buffer);
    if (asked === page.asked) return null;
    if (image) sharing.write({ file, at: 12, size: 8 }, Int32Array.of(image.texture.width, image.texture.height));
    const following = place => 4 * ((old >> 2) % LAST + 1) + place;
    const free = [0, 1, 2].find(n => n !== (old & 3) && n !== read - 1), newest = following(free);
    return {
      place: { file, at: HEAD + free * size, size, last: { at: 4, value: newest } },
      done: () => Object.assign(page, { asked, newest }),
      black() {
        if ((old & 3) === BLACK) return;
        const newest = following(BLACK);
        sharing.write({ file, at: 4, size: 4 }, Int32Array.of(newest));
        Object.assign(page, { asked, newest });
      },
    };
  }

  function arrange(wanted) {
    const files = {};
    for (const [id, page] of all) if (wanted[id]?.width !== page.width || wanted[id].height !== page.height) {
      leave(page, page.flight);
      all.delete(id);
    }
    for (const id in wanted) if (!all.has(id)) {
      all.set(id, open(wanted[id]));
      files[id] = all.get(id).path;
    }
    show();
    return files;
  }

  return { arrange, ids: () => all.keys(), fault: id => all.get(id)?.fault };
};
