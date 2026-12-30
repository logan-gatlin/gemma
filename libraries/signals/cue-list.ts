import { all, type Step, type Range } from "@gemma/core";
import { clamp, rises, soon } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";

const width = 256, head = 40, rows = 5, pitch = 32, foot = head + rows * pitch + 6, height = foot + 58;
const red = "#ff7664", amber = "#ffd37a";
type Names = readonly (string | null)[];
interface Cue { key: string; name: string }

function locate(keys: Names, key?: string) {
  if (key == null) return null;
  const index = keys.indexOf(key);
  return index >= 0 && keys.lastIndexOf(key) === index ? index : null;
}

function cue(names: Names, keys: Names, index: number | null): Cue | null {
  if (index === null) return null;
  const key = keys[index], name = names[index];
  return key != null && name != null && locate(keys, key) === index ? { key, name } : null;
}

interface Stage {
  names?: Names | null;
  keys?: Names | null;
  select?: number | null;
  go?: boolean | null;
  live?: number | null;
  next?: number | null;
  taken?: boolean;
  playing?: Cue | null;
  armed?: Cue | null;
  started?: boolean;
}

type Row = {
  /** The names of the cues in show order. */
  names: readonly (string | null)[] | null;
  /** A stable, unique key for each row, required if names repeat or change. */
  keys?: readonly (string | null)[] | null;
  /** Arms a row counted from 0, after the current take if changed at the same time as Go. */
  select?: Step<1> | null;
  /** While off, Go is disabled and a press is discarded. */
  ready: boolean | null;
  /** Takes the armed row live each time this turns on. */
  go?: boolean | null;
};

type Result = {
  /** The live row, counted from 0, or empty if it is missing or nothing has been taken. */
  live: number | null;
  /** The row that Go will take, counted from 0. */
  next: number | null;
  /** On for one tick when a row goes live, even if it was already live. */
  taken: boolean | null;
};

export default class CueList {
  static meta = {
    name: "Cue List",
    accent: "#61e3c2",
    description: "Choose a row and press Go to take it live and arm the following row",
    tags: ["show", "cue", "stage", "playlist", "scene", "next", "live", "go", "trigger", "setlist", "sequence"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M8 4h8M8 9h8M8 14h8M2 6.5 5 9l-3 2.5z"/>
    </svg>`,
  };
  ready = true;
  go = false;

  top: Range<0> & Step<1> = 0;
  row: Step<1> | null = null;
  pressed = false;
  pending = false;
  private stages: Stage[] = [];

  execute(given: readonly Row[]): Result[] {
    const { pending, row } = this;
    this.pending = false;
    this.row = null;
    this.stages.length = given.length;
    return given.map((input, i) => {
      const stage = this.stages[i] ??= {};
      const { names, keys, select, ready, go } = input, list = names ?? [], ids = keys === undefined ? list : keys ?? [];
      const changed = stage.names !== names || stage.keys !== keys;
      let playing = stage.playing ?? null;
      let live = changed ? locate(ids, playing?.key) : stage.live ?? null;
      if (live !== null && list[live] == null) live = null;
      if (changed && live !== null) playing = cue(list, ids, live);
      const prior = changed ? locate(ids, stage.armed?.key) : stage.next ?? null;
      let next = row ?? (!stage.started && list.length ? 0 : prior);
      if (select != null && select !== stage.select) next = select;
      const press = pending || rises(input, { go: stage.go }, "go");
      const take = ready && press && stage.next != null && cue(list, ids, prior);
      if (take && prior !== null) {
        live = prior;
        playing = take;
        if (next === prior) next = Math.min(prior + 1, list.length - 1);
        soon();
      }
      const found = next === null ? null : !changed && next === stage.next ? stage.armed : cue(list, ids, next);
      stage.armed = found ?? (next === prior ? stage.armed : null);
      stage.started ||= !!list.length;
      stage.names = names;
      stage.keys = keys;
      stage.select = select;
      stage.go = go;
      stage.playing = playing;
      stage.live = live;
      stage.next = found ? next : null;
      stage.taken = !!take;
      return { live, next: stage.next, taken: stage.taken };
    });
  }

  display({ names, ready }: Row) {
    const { top, pressed } = this, { live, next, playing, taken } = this.stages[all().index] ?? {};
    const list = names ?? [], most = Math.max(0, list.length - rows), first = Math.min(most, Math.floor(top)), right = width - (most ? 28 : 4);
    const down = !!(taken || pressed), lift = travel("key", down ? 1 : 5, down ? 80 : 180), enabled = ready && next != null;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, foot - 2, "glass");
      p.rect(4, 4, width - 8, head - 8, { radius: 4, fill: playing ? "#4c2525" : "#141b1f" });
      p.circle(18, 20, 5, playing ? red : "#3a4143");
      const title = !playing ? "—" : live == null ? `Missing · ${playing.name}` : `${live}    ${playing.name}`;
      p.show(title, 34, 4, width - 44, head - 8, { size: 16, align: "start", color: playing ? red : "quiet" });
      if (!list.length) p.show("No cues", 0, head, width, rows * pitch, { color: "quiet" });
      list.slice(first, first + rows).forEach((name, i) => {
        const at = first + i, y = head + i * pitch, armed = at === next, color = armed ? amber : at === live ? red : "bright";
        if (armed) {
          p.rect(4, y, right - 4, pitch, { fill: "#483821", stroke: "#a88242", radius: 4 });
          p.path(`M13 ${y + 10}l9 6-9 6Z`, amber);
        } else if (at === live) p.circle(17, y + 16, 4, red);
        p.show(at, 24, y, 35, pitch, { color: armed ? amber : "quiet", align: "end", size: 13 });
        p.show(name, 72, y, right - 80, pitch, { color, align: "start", size: 15 });
        if (name != null) p.rect(4, y, right - 4, pitch, { cursor: "pointer", onPress: () => { this.row = at; } });
      });
      if (most) {
        const track = rows * pitch - 52, span = Math.max(16, track * rows / list.length);
        p.rect(right + 9, head + 26, 9, track, "hole");
        p.rect(right + 10, head + 26 + first / most * (track - span), 7, span, { radius: 3, fill: "steel" });
        p.rect(right, head + 26, 26, track, { cursor: "ns-resize", onDrag: ({ dy }) => { this.top = clamp(Math.round(first + dy * most / (track - span)), 0, most); } });
        for (const dir of [-1, 1]) p.show(dir < 0 ? "▴" : "▾", right, dir < 0 ? head : foot - 32, 26, 26, { color: "quiet", size: 18, onPress: () => { this.top = clamp(first + dir, 0, most); } });
      }
      const y = foot + 9 - lift;
      p.rect(0, foot + 2, width, 56, "hole");
      p.rect(4, foot + 8, width - 8, 46, { radius: 7, fill: "#123d35" });
      p.rect(4, y, width - 8, 44, { radius: 7, fill: enabled ? ["#95f2c5", "#4fc696"] : ["#485450", "#36413f"], lift: lift / 2 });
      const ink = enabled ? "#113b31" : "quiet";
      p.show("GO", 10, y, 60, 44, { size: 21, color: ink });
      if (next != null) p.show(`${next}   ${list[next] ?? ""}`, 77, y, width - 97, 44, { size: 15, color: ink, align: "start" });
      if (taken) p.circle(width - 15, y + 22, 4, "#ffffff");
      if (enabled || pressed) p.rect(0, foot, width, 58, { cursor: "pointer", onDrag: ({ held }) => {
        if (held && !this.pressed) this.pending = true;
        this.pressed = held;
      } });
    });
    return plate(panel.ports({ output: "live", at: 20 / height }).ports({ input: "names", at: 22 / height }).ports({ input: "keys", at: 70 / height })
      .ports({ input: "select", output: "next", at: (head + rows * pitch / 2) / height }).ports({ input: "ready", at: (foot - 22) / height })
      .ports({ input: "go", output: "taken", at: (foot + 28) / height }));
  }
}
