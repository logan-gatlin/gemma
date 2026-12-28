import type { Table } from "@gemma/core";
import { deflateSync } from "node:zlib";
import type { Tokenizer } from "@huggingface/tokenizers";
import { floats, integers, type Session } from "./onnx-runtime.ts";

type Tensor = ReturnType<Session["run"]>[string];
export interface Piece { text: string; start: number; end: number }
export interface Generation {
  readonly decoder_start_token_id: number; readonly eos_token_id: number; readonly no_timestamps_token_id: number;
  readonly lang_to_id?: Table<number>; readonly task_to_id?: Table<number>;
  readonly begin_suppress_tokens?: number[]; readonly suppress_tokens?: number[];
  readonly alignment_heads?: [number, number][];
}

function best(scores: ReturnType<typeof floats>) {
  let index = 0;
  for (let i = 1; i < scores.length; i++) if (scores[i] > scores[index]) index = i;
  return index;
}

function logChance(scores: ReturnType<typeof floats>, token: number) {
  const selected = scores[token];
  let sum = 0;
  for (let i = 0; i < scores.length; i++) sum += Math.exp(scores[i] - selected);
  return -Math.log(sum);
}

export function collapse(output: Tensor, vocabulary: readonly string[], blank: number, duration: number, stride: number) {
  const [, frames, size] = output.dims, values = floats(output), pieces: Piece[] = [];
  let previous = blank, word: Piece | undefined;
  for (let i = 0; i < frames; i++) {
    const id = best(values.subarray(size * i, size * (i + 1))), token = vocabulary[id];
    if (id !== blank && token && !token.startsWith("<")) {
      if (previous !== id) {
        if (token === "|" || token === " " || token.startsWith("▁")) word = undefined;
        const text = token === "|" ? "" : token.replace(/^▁/, "").trim();
        if (text) {
          if (!word) {
            word = { text: "", start: i * stride, end: 0 };
            pieces.push(word);
          }
          word.text += text;
        }
      }
      if (word) word.end = Math.min(duration, (i + 1) * stride);
    }
    previous = id;
  }
  return { text: pieces.map(word => word.text).join(" "), pieces };
}

function boundaries(attention: Table<Tensor>, heads: [number, number][], tokens: number, frames: number) {
  const rows = tokens + 1, weights = new Float32Array(rows * frames), scores = new Float32Array(weights.length);
  const window = new Float32Array(7);
  for (const [layer, head] of heads) {
    const data = attention["cross_attentions." + layer], [, count, length, width] = data.dims;
    if (head < 0 || head >= count || width < frames) continue;
    const values = floats(data), offset = ((head + 1) * length - rows) * width;
    for (let t = 0; t < frames; t++) {
      let mean = 0, squares = 0;
      for (let i = 0; i < rows; i++) {
        const value = values[offset + i * width + t];
        mean += value / rows;
        squares += value * value / rows;
      }
      const scale = 1 / Math.sqrt(Math.max(1e-16, squares - mean * mean));
      for (let i = 0; i < rows; i++) scores[i * frames + t] = (values[offset + i * width + t] - mean) * scale;
    }
    for (let j = 0; j < weights.length; j++) {
      const t = j % frames;
      for (let k = 0; k < 7; k++) window[k] = scores[j - t + Math.max(0, Math.min(frames - 1, t + k - 3))];
      weights[j] += window.sort()[3];
    }
  }
  const path = new Uint8Array(weights.length), times = new Array<number>(rows);
  for (let j = 0; j < weights.length; j++) {
    const left = j % frames ? scores[j - 1] : -Infinity;
    const up = j >= frames ? scores[j - frames] : -Infinity;
    const diagonal = j >= frames && j % frames ? scores[j - frames - 1] : -Infinity;
    const score = Math.max(left, up, diagonal);
    scores[j] = (j ? score : 0) + weights[j];
    path[j] = score === diagonal ? 2 : score === left ? 1 : 0;
  }
  for (let j = weights.length - 1; j >= 0;) {
    times[Math.floor(j / frames)] = (j % frames) * 0.02;
    j -= path[j] === 2 ? frames + 1 : path[j] === 1 ? 1 : frames;
  }
  return times;
}

function words(tokenizer: Tokenizer, tokens: number[], times: number[]) {
  const pieces: Piece[] = [];
  let start = 0;
  for (let i = 0; i < tokens.length; i++) {
    const text = tokenizer.decode(tokens.slice(start, i + 1));
    if (text.includes("�") && i + 1 < tokens.length) continue;
    const previous = pieces.at(-1);
    if (previous && !/^[\s\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Thai}]/u.test(text)) {
      previous.text += text;
      previous.end = times[i + 1];
    } else if (text.trim()) pieces.push({ text: text.trim(), start: times[start], end: times[i + 1] });
    start = i + 1;
  }
  return pieces;
}

export function transcribe(session: Session, hidden: Tensor, tokenizer: Tokenizer, params: Generation, duration: number) {
  const { decoder_start_token_id, eos_token_id, task_to_id, no_timestamps_token_id, lang_to_id, alignment_heads = [] } = params;
  const ids = [decoder_start_token_id];
  const run = (wanted: Table<null>) => session.run({ input_ids: integers(BigInt64Array.from(ids.map(BigInt)), 1, ids.length), encoder_hidden_states: hidden }, wanted, {});
  const next = () => {
    const { logits } = run({ logits: null });
    return floats(logits).subarray(-logits.dims[2]);
  };
  const first = next(), noSpeech = Math.exp(logChance(first, no_timestamps_token_id - 1));
  const empty = { text: "", pieces: [] };
  if (noSpeech > 0.85) return empty;
  if (lang_to_id && task_to_id) {
    const languages = Object.values(lang_to_id);
    ids.push(languages.reduce((a, b) => first[a] > first[b] ? a : b), task_to_id.transcribe);
  }
  ids.push(no_timestamps_token_id);
  const prompt = ids.length;
  let logProbability = 0;
  for (let i = 0; i < Math.min(160, 12 + duration * 12); i++) {
    const scores = next();
    for (const id of params.suppress_tokens ?? []) scores[id] = -Infinity;
    if (!i) for (const id of params.begin_suppress_tokens ?? []) scores[id] = -Infinity;
    const token = best(scores.subarray(0, eos_token_id + 1));
    if (token === eos_token_id) break;
    logProbability += logChance(scores, token);
    ids.push(token);
  }
  const tokens = ids.slice(prompt), text = tokenizer.decode(tokens).trim();
  if (!text || noSpeech > 0.6 && logProbability / tokens.length < -1 ||
      Buffer.byteLength(text) > 2.4 * deflateSync(text).length || /^(?:[♪♫\s]+|[[(](?:music|applause|silence|noise)[\])])$/i.test(text)) return empty;
  const heads = alignment_heads.filter(([layer]) => session.outputMetadata.some(out => out.name === "cross_attentions." + layer));
  if (!heads.length) return { text, pieces: [{ text, start: 0, end: duration }] };
  const attention = run(Object.fromEntries(heads.map(([layer]) => ["cross_attentions." + layer, null])));
  const times = boundaries(attention, heads, tokens.length, Math.max(1, Math.floor(duration * 50)));
  return { text, pieces: words(tokenizer, tokens, times) };
}
