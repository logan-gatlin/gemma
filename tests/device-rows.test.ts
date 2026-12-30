import { afterEach, expect, test } from "bun:test";
import Lights from "../libraries/devices/lights.ts";
import Notes from "../libraries/devices/notes.ts";
import NotesOut from "../libraries/devices/notes-out.ts";

const media = Symbol.for("gemma.media"), before = Reflect.get(globalThis, media);
afterEach(() => { Reflect.set(globalThis, media, before); });

test("Notes Out holds the chord, releases one key and then releases the rest", () => {
  const node = new NotesOut(), chords: number[][] = [];
  node.device = "midi:Desk";
  Reflect.set(globalThis, media, { write: (_: string, notes: Uint8Array[] | null) => chords.push(notes?.map(note => note[1]) ?? []) });
  const chord = [60, 64, 67].map(pitch => ({ pitch, velocity: 1, pressed: true, channel: 1 }));
  node.execute(chord);
  chord[2].pressed = false;
  node.execute(chord);
  node.execute([]);
  expect(chords).toEqual([[60, 64, 67], [60, 64], []]);
});

test("Lights keeps both universes live until their rows disappear", () => {
  const node = new Lights(), live = new Map<number, number>();
  node.protocol = "sACN";
  Reflect.set(globalThis, media, { typeOf: () => undefined, sendLights: (i: number, data: Buffer[] | null) =>
    data ? live.set(i, JSON.parse(data[0].toString()).universe) : live.delete(i) });
  const rows = [1, 2].map(universe => ({ universe, levels: [1], sendTo: "" }));
  node.execute(rows);
  expect([...live.values()]).toEqual([1, 2]);
  node.execute(rows.slice(1));
  expect([...live.values()]).toEqual([2]);
  node.execute([]);
  expect(live.size).toBe(0);
});

test("Notes sends the full column at each press and release between pictures", () => {
  const node = new Notes(), sent: unknown[] = [];
  node.keyboard = "Notes on Desk";
  Reflect.set(globalThis, media, {
    connection: () => 1, cabled: () => true, read: () => [[144, 64, 127], [128, 64, 0]],
    deliver: (_: string, events: { pressed: boolean[][] }[]) => sent.push(events.map(event => event.pressed)),
  });
  node.execute([{ count: 1 }, { count: 2 }]);
  expect(sent).toEqual([[[[true], [true, false]], [[false], [false, false]]]]);
});
