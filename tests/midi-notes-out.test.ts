import { afterEach, expect, test } from "bun:test";
import MidiNotesOut from "../libraries/devices/midi-notes-out.ts";

const media = Symbol.for("gemma.media"), before = Reflect.get(globalThis, media);
afterEach(() => { Reflect.set(globalThis, media, before); });

test("MIDI Notes Out releases the note on the old device when switching keyboards", () => {
  const node = new MidiNotesOut(), sent: unknown[] = [];
  Reflect.set(globalThis, media, { write: (wire: string, notes: Uint8Array[] | null) => sent.push([wire, notes?.map(note => note[1])]) });
  const key = { pitch: 60, velocity: 1, pressed: true, channel: 1 };
  node.device = "midi:Desk";
  node.execute(key);
  node.device = "midi:Keys";
  node.execute({ ...key, pitch: [60, 64, 67] });
  node.execute({ ...key, pressed: false });
  expect(sent).toEqual([["midi:Desk", [60]], ["midi:Desk", undefined], ["midi:Keys", [60, 64, 67]], ["midi:Keys", undefined]]);
});
