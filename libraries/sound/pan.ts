import { delta, type Vector2, type Sound, type Range, type Step } from "@gemma/core";
import { glide, next, ramp, stereo, type Ramp } from "@gemma/core/blocks.ts";
import { controlDrag, period, soundSpan } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, type Look } from "@gemma/ui";

const width = 264, height = 124, ear = { x: width / 2, y: height - 26, r: 19 }, reach = 82;
const { asin, cos, PI, sin, SQRT2 } = Math;

function gains(position: number) {
  const far = SQRT2 * sin(PI / 4 * (1 - Math.abs(position))), near = SQRT2 * cos(PI / 4 * (1 - Math.abs(position)));
  return position < 0 ? [near, far] : [far, near];
}

function scene(position: number | null, sounding: boolean) {
  const { x, y, r } = ear, color = sounding ? "cable" : "quiet";
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.path(`M${x - reach} ${y}a${reach} ${reach} 0 0 1 ${2 * reach} 0M${x} ${y - reach - 4}v8`, { stroke: "faint", width: 1.4 });
    if (position === null) return void p.show(null, 0, 0, width, height);
    const angle = PI / 2 * position, at: Vector2 = [x + reach * sin(angle), y - reach * cos(angle)];
    gains(position).forEach((level, side) => {
      const sign = side ? 1 : -1, share = level / SQRT2;
      p.path([at, [x + sign * (r + 3), y - 2]], { stroke: color, opacity: 0.1 + 0.75 * share, width: 1 + 1.6 * share });
      for (let i = 0; i < 3; i++) {
        const out = r + 9 + 6 * i, lit = share > (i + 0.5) / 3.2;
        p.path(`M${x + sign * out * cos(0.5)} ${y - out * sin(0.5)}a${out} ${out} 0 0 ${side} 0 ${2 * out * sin(0.5)}`, { stroke: lit ? color : "faint", width: 2 });
      }
      p.rect(x + sign * (r + 0.5) - 2.5, y - 6, 5, 12, { radius: 2.5, fill: "steel" });
    });
    p.path(`M${x - 5} ${y - r + 2}l5 -8l5 8Z`, "#8d979a");
    p.circle(x, y, r, ["#8d979a", "#4a5458"]);
    const grip = { cursor: "ew-resize", onDrag: controlDrag("pan", ({ dx }) => ({ pan: dx ? Number((asin(moved(sin(angle), dx, 1 / reach, { min: -1, max: 1, stops: [0] })) * 2 / PI).toPrecision(5)) : position })) } satisfies Look;
    p.rect(0, 0, width, height, grip);
    p.circle(...at, 8, { fill: "handle", color: "hand", ...grip });
  }).ports({ input: "sound", output: "sound" });
}

function matrix(pan: number) {
  const [left, right] = gains(pan), near = 1 - Math.abs(pan) * (1 - SQRT2 / 2);
  return pan < 0 ? [near, left - near, 0, right] : [left, 0, right - near, near];
}

type Row = {
  /** The sound to move. */
  sound: Sound | null;
  /** Where it is heard, from -1 for left to 1 for right. */
  pan: Range<-1, 1> & Step<0.01> | null;
};

type Result = {
  /** The sound at its new place. */
  sound: Sound | null;
};

export default class Pan {
  static meta = {
    name: "Pan", accent: "#f0a35e",
    description: "Move a sound to the left or the right",
    tags: ["audio", "panorama", "stereo", "balance", "left", "right", "position", "place", "side", "spread"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 9h15M4.5 6l-3 3 3 3M13.5 6l3 3-3 3"/><circle cx="9" cy="9" r="2.2" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  private gains: (Ramp[] | undefined)[] = [];
  pan: Range<-1, 1> & Step<0.01> = 0;

  execute(given: readonly Row[]): Result[] {
    this.gains.length = given.length;
    return given.map(({ sound, pan }, index) => {
      const last = this.gains[index];
      if (!sound || pan === null) {
        this.gains[index] = undefined;
        return { sound: null };
      }
      delta();
      const samples = stereo(sound.samples.length / 2);
      const { frames, wait } = glide(sound.rate, period(), samples.length / 2, soundSpan(sound.rate).live);
      const shares = matrix(pan).map((value, i) => ramp(last?.[i], value, frames, wait));
      for (let i = 0; i < samples.length; i += 2) {
        const left = sound.samples[i], right = sound.samples[i + 1];
        samples[i] = next(shares[0]) * left + next(shares[1]) * right;
        samples[i + 1] = next(shares[2]) * left + next(shares[3]) * right;
      }
      this.gains[index] = shares;
      return { sound: { ...sound, samples } };
    });
  }

  display({ sound, pan }: Row) {
    return plate(scene(pan, sound !== null), field("pan"));
  }
}
