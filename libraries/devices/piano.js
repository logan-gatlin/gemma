import { instruments } from "@gemma/core";
import { width } from "./learn.js";

const { amber } = instruments;
const names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
export const nameOf = pitch => names[pitch % 12] + (Math.floor(pitch / 12) - 1);

const keys = Array.from({ length: 88 }, (_, i) => {
  const pitch = 21 + i, octave = Math.floor(pitch / 12), step = pitch % 12;
  const black = names[step].length > 1;
  return { pitch, black, at: octave * 7 + [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6][step] - 12 };
});
const key = 4;
export const height = 42;

export const piano = pressed => instruments.face(width, height, ({ draw }) => {
  draw.rect(0, 0, width, height, { radius: 4, fill: "#14191b" });
  for (const dark of [false, true])
    for (const { pitch, black, at } of keys) {
      if (black !== dark) continue;
      const on = pressed.has(pitch);
      if (black) draw.rect(2 + at * key - 1.4, 3, 2.8, 23, { radius: 0.6, fill: on ? amber : "#1b2123" });
      else draw.rect(2 + at * key + 0.2, 3, key - 0.4, height - 6, { radius: 0.8, fill: on ? amber : "#f2efe2" });
    }
});
