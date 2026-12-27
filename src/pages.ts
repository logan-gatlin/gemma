import type { Picture, Size, Table } from "../libraries/core/index.ts";
import type { Door, Doors, Sharing, Shown } from "./types.ts";

interface Page extends Door { readonly file: number; readonly path: string; readonly size: number; newest: number }

export default (api: { readonly sharing: Sharing; readonly doors: Doors; seen(name: string, id?: string): Shown | undefined; changed(ids: string[]): void }) => {
  "use strict";
  const { sharing, seen, doors: { houses, leave, show } } = api;
  const HEAD = 64, BLACK = 3, LAST = 2 ** 29 - 1;
  const all = new Map<string, Page>();
  const monitors = new Map<string, string>();
  houses.push(() => Array.from(all, ([id, page]) => {
    const name = monitors.get(id);
    return [page, name ? seen("screen:" + name, id) : seen(id)] as const;
  }));

  function open({ width, height }: Size) {
    const size = Math.ceil(width / 64) * 256 * height;
    const page: Page = { ...sharing.page(HEAD + 3 * size), width, height, size, newest: 0, given: undefined, made: null, flight: null, fault: null, take: image => take(page, image) };
    return page;
  }

  function take(page: Page, image: Picture | null) {
    const { file, size, newest: old } = page, head = sharing.read({ file, at: 0, size: 12 }), [shown, , read] = head ? new Int32Array(head.buffer) : [];
    if (shown !== old) return null;
    const following = (place: number) => 4 * ((old >> 2) % LAST + 1) + place;
    const free = [0, 1, 2].find(n => n !== (old & 3) && n !== read - 1) ?? 0, newest = following(free);
    if (image) sharing.write({ file, at: 12 + 8 * free, size: 8 }, Int32Array.of(image.width, image.height));
    return {
      place: { file, at: HEAD + free * size, size, last: { at: 4, value: newest } },
      done: () => Object.assign(page, { newest }),
      black() {
        if ((old & 3) === BLACK) return;
        const newest = following(BLACK);
        sharing.write({ file, at: 4, size: 4 }, Int32Array.of(newest));
        page.newest = newest;
      },
    };
  }

  function arrange(wanted: Table<Size & { readonly name?: string }>) {
    const changed: string[] = [];
    for (const id of new Set([...monitors.keys(), ...Object.keys(wanted)])) {
      const name = wanted[id]?.name;
      if (monitors.get(id) === name) continue;
      if (name) monitors.set(id, name);
      else monitors.delete(id);
      changed.push(id);
    }
    if (changed.length) api.changed(changed);
    const files: Record<string, string> = {};
    for (const [id, page] of all) if (wanted[id]?.width !== page.width || wanted[id].height !== page.height) {
      leave(page, page.flight);
      all.delete(id);
    }
    for (const id in wanted) if (!all.has(id)) {
      const page = open(wanted[id]);
      all.set(id, page);
      files[id] = page.path;
    }
    show();
    return files;
  }

  return { arrange, monitor: (id: string) => monitors.get(id), ids: () => monitors.keys(), fault: (id: string) => all.get(id)?.fault };
};
