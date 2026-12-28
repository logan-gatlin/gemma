import type { Piece } from "./hub-words.ts";

interface Word extends Piece { readonly space: string; readonly key: string }
interface Phrase { readonly pieces: readonly Piece[]; readonly text: string }
export interface Span { readonly from: number; readonly start: number; readonly end: number; readonly final: boolean }

function timed({ pieces, text }: Phrase, span: Span) {
  const length = pieces.length, step = Math.min(0.02, (span.end - span.start) / length);
  let previous = Math.max(0, span.start), offset = 0;
  return pieces.map((piece, i) => {
    const latest = span.end - step * (length - i - 1);
    const start = Math.max(previous, Math.min(latest - step, span.from + piece.start));
    const end = Math.max(start + step, Math.min(latest, span.from + piece.end));
    previous = end;
    const at = text.indexOf(piece.text, offset), space = i && at === offset ? "" : " ";
    offset = at + piece.text.length;
    const key = piece.text.toLowerCase().replace(/[\p{P}\s]/gu, "") || piece.text;
    return { text: piece.text, start, end, key, space };
  });
}

const same = (a: Word, b: Word) => a.key === b.key && Math.abs(a.end - b.end) < 0.65;

function following(fixed: Word[], words: Word[]) {
  const last = fixed.at(-1);
  if (!last || !words.length || last.end <= words[0].start) return 0;
  let next = 0, best = words[0].start - last.end;
  for (let i = 0; i < words.length; i++) {
    const word = words[i];
    const score = (same(last, word) ? 1 : 0) + (i && fixed.length > 1 && same(fixed[fixed.length - 2], words[i - 1]) ? 0.5 : 0) - Math.abs(word.end - last.end);
    if (score > best) {
      best = score;
      next = i + 1;
    }
  }
  while (next < words.length && words[next].end <= last.end) next++;
  if (next < words.length) words[next].start = Math.max(last.end, words[next].start);
  return next;
}

function agreement(before: Word[], now: Word[], until: number) {
  let count = 0;
  for (let i = 0; i < now.length && now[i].end < until; i++) {
    if (i === count && i < before.length && same(before[i], now[i])) count++;
    else if (i && before.some((word, j) => j && same(word, now[i]) && same(before[j - 1], now[i - 1]))) count = i + 1;
  }
  return count;
}

const join = (words: Word[]) => words.map(word => word.space + word.text).join("").trimStart();

export class Transcript {
  private fixed: Word[] = [];
  private draft: Word[] = [];
  private from = -Infinity;
  private heard = 0;
  value = { text: "", partial: "", pieces: [] as string[], starts: [] as number[], ends: [] as number[] };

  accept(span: Span, result: Phrase) {
    const { pieces } = result;
    if (!span.final && (!pieces.length || pieces.some((word, i) => i >= 4 && word.end - pieces[i - 4].end < 0.08))) return;
    const words = timed(result, span);
    if (span.from > this.from) {
      const until = Math.max(span.from, this.heard - 0.75);
      while (this.draft.length && this.draft[0].end <= until) this.fixed.push(this.draft.shift()!);
    }
    const fresh = words.slice(following(this.fixed, words));
    if (!span.final && this.draft.length) {
      let expected = this.draft.length;
      for (let i = this.fixed.length - 1; i >= 0 && this.fixed[i].start >= span.from; i--) expected++;
      if (!fresh.length || expected > 1.5 * words.length && expected > 3) return;
    }
    const count = span.final ? fresh.length : span.end - span.from > 2.5 ? agreement(this.draft, fresh, this.heard - 0.75) : 0;
    this.fixed.push(...fresh.slice(0, count));
    this.draft = fresh.slice(count);
    this.heard = span.end;
    this.from = span.from;
    const all = this.fixed.concat(this.draft);
    this.value = { text: join(all), partial: join(this.draft), pieces: all.map(p => p.text), starts: all.map(p => p.start), ends: all.map(p => p.end) };
  }
}
