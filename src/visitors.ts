export const NETWORKS = "networks:", LIMIT = 1024;

export interface Binding { readonly host?: string; readonly port: number }
export type Turn = readonly [id: number, what: "came" | "sent" | "away" | "went" | "lost" | "present", text?: string];
interface Message { readonly id: number; readonly value: unknown }
interface Cursor { next?: number; missed?: number }

function frozen(text: string) {
  const root: unknown = JSON.parse(text), stack = [root];
  while (stack.length) {
    const part = stack.pop();
    if (part && typeof part === "object") {
      Object.freeze(part);
      for (const child of Object.values(part)) stack.push(child);
    }
  }
  return root;
}

const CAPACITY = 12e6;
export class Replies {
  constructor(readonly id: number, readonly session: string) {}
  private readonly waiting: { order: number; bytes: number; writer: string }[] = [];
  private size = 0;
  private ahead?: { by: object; count: number; size: number };

  prepare(by: object, writer: string, text: string) {
    const bytes = Buffer.byteLength(text);
    if (this.ahead?.by !== by) this.ahead = { by, count: 0, size: 0 };
    const check = (count: number, size: number) => {
      if (this.waiting.length + count > LIMIT || this.size + size > CAPACITY)
        throw `Visitor ${this.id} can have at most ${LIMIT} replies or ${CAPACITY / 1e6} MB waiting. Wait for the visitor to ask for more.`;
    };
    check(this.ahead.count + 1, this.ahead.size + bytes);
    this.ahead.count++;
    this.ahead.size += bytes;
    return (order: number) => {
      this.ahead = undefined;
      check(1, bytes);
      this.waiting.push({ order, bytes, writer });
      this.size += bytes;
    };
  }

  finish(through: number, failed: (writer: string) => void) {
    while (this.waiting.length && (!through || this.waiting[0].order <= through)) {
      const { bytes, writer } = this.waiting.shift()!;
      this.size -= bytes;
      if (!through) failed(writer);
    }
    return !this.waiting.length;
  }
}

const empty = Object.freeze([]);
export class Visitors {
  readonly connected = new Map<number, Replies>();
  private readonly values = new Map<number, unknown>();
  private readonly messages: Message[] = [];
  private start = 0;
  private end = 0;
  private first = 0;
  clear = false;

  advance(turns: readonly Turn[]) {
    this.start = this.end;
    this.clear = false;
    for (const [id, what, text] of turns) {
      if (what === "lost") {
        this.first = ++this.end;
      } else if (what === "present") {
        const present = new Map<number, string | null>(JSON.parse(text!));
        for (const id of this.connected.keys()) if (!present.get(id)) this.connected.delete(id);
        for (const id of this.values.keys()) if (!present.has(id)) this.values.delete(id);
        for (const [id, session] of present) {
          if (session && this.connected.get(id)?.session !== session) this.connected.set(id, new Replies(id, session));
          if (!this.values.has(id)) this.values.set(id, null);
        }
      } else if (what === "came") {
        this.connected.set(id, new Replies(id, text!));
        this.values.set(id, null);
      } else if (what === "sent") {
        let value: unknown;
        try { value = frozen(text!); } catch { continue; }
        this.messages[this.end++ % LIMIT] = { id, value };
        this.first = Math.max(this.first, this.end - LIMIT);
        this.values.set(id, value);
      } else {
        this.connected.delete(id);
        if (what === "went") this.values.delete(id);
      }
    }
  }

  read(cursor: Cursor, link: string, now: number) {
    const from = cursor.next ?? this.start, sent = new Map<number, unknown[]>();
    if (from < this.first) cursor.missed = now;
    cursor.next = this.end;
    for (let i = Math.max(from, this.first); i < this.end; ++i) {
      const { id, value } = this.messages[i % LIMIT];
      const list = sent.get(id);
      if (list) list.push(value);
      else sent.set(id, [value]);
    }
    const visitors = [];
    for (const [id, value] of this.values) visitors.push(Object.freeze({ id, value, sent: Object.freeze(sent.get(id) ?? empty) }));
    for (const [id, list] of sent) if (!this.values.has(id)) visitors.push(Object.freeze({ id, value: list.at(-1), sent: Object.freeze(list) }));
    if (sent.size) this.clear = true;
    return Object.freeze({ link, visitors: Object.freeze(visitors) });
  }
}
