export const NETWORKS = "networks:", LIMIT = 1024;

export interface Binding { readonly host?: string; readonly port: number }
export type Turn = readonly [id: number, what: "came" | "sent" | "away" | "went" | "lost" | "present" | "full", text?: string, size?: number];
export interface Heard { released: number; kept?: Map<number, number> }
interface Message { readonly id: number; readonly value: unknown; readonly size: number }
interface Cursor { next?: number; missed?: number }

export function inboxSpace() {
  const os = process.getBuiltinModule("node:os");
  return Math.min(os.freemem(), process.constrainedMemory() || os.totalmem()) / 32;
}

function frozen(text: string) {
  const root: unknown = JSON.parse(text);
  if (!root || typeof root !== "object") return root;
  const stack = [root];
  function visit(part: object, depth: number) {
    if (!depth) {
      stack.push(part);
      return;
    }
    if (Array.isArray(part)) {
      for (const child of part) if (child && typeof child === "object") visit(child, depth - 1);
    } else {
      for (const key in part) {
        const child = (part as Record<string, unknown>)[key];
        if (child && typeof child === "object" && Object.hasOwn(part, key)) visit(child, depth - 1);
      }
    }
    Object.freeze(part);
  }
  while (stack.length) visit(stack.pop()!, 64);
  return root;
}

export const CAPACITY = 12e6;
export class Replies {
  constructor(readonly id: number, readonly session: string) {}
  private readonly waiting: { order: number; bytes: number; writer: string }[] = [];
  private size = 0;
  private ahead?: { by: object; count: number; size: number };

  prepare(by: object, writer: string, text: string) {
    const bytes = Buffer.byteLength(text);
    if (this.ahead?.by !== by) this.ahead = { by, count: 0, size: 0 };
    const check = (count: number, size: number) => {
      const total = this.waiting.length + count;
      if (total > LIMIT || total > 1 && this.size + size > CAPACITY)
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

export class Waiting {
  private list: Turn[] = [];
  private count = 0;
  lost = false;

  add(turn: Turn, visitors: ReadonlyMap<string, { id: number; came: Turn; web?: unknown }>) {
    let dropped: Turn | undefined;
    if (turn[1] === "sent" && ++this.count > LIMIT) {
      [dropped] = this.list.splice(this.list.findIndex(([, what]) => what === "sent"), 1);
      this.count--;
      this.lost = true;
    }
    this.list.push(turn);
    if (this.list.length >= LIMIT * 2) {
      const came = new Set(Array.from(visitors.values(), visitor => visitor.came));
      const present = Array.from(visitors.values(), ({ id, web }) => [id, !!web]);
      const full = this.list.find(([, what]) => what === "full");
      this.list = this.list.filter(item => item[1] === "sent" || came.has(item) || item === full);
      this.list.push([0, "present", JSON.stringify(present)]);
    }
    return dropped;
  }

  take(count: number) {
    if (this.lost) this.list.unshift([0, "lost"]);
    this.lost = false;
    const turns = this.list.splice(0, count);
    for (const [, what] of turns) if (what === "sent") --this.count;
    return turns;
  }
}

const empty = Object.freeze([]);
export class Visitors {
  readonly connected = new Map<number, Replies>();
  private readonly values = new Map<number, Message | null>();
  private readonly messages: Message[] = [];
  private readonly space = inboxSpace();
  private size = 0;
  private start = 0;
  private end = 0;
  private first = 0;
  clear = false;
  full?: number;

  private forget() {
    const i = this.first++ % LIMIT;
    this.size -= this.messages[i].size;
    delete this.messages[i];
  }

  advance(turns: readonly Turn[], now: number) {
    this.start = this.end;
    this.clear = false;
    const heard: Heard = { released: 0 };
    const replace = (id: number, next?: Message | null) => {
      const before = this.values.get(id)?.size ?? 0, after = next?.size ?? 0;
      heard.released += before;
      if (before !== after) (heard.kept ??= new Map()).set(id, after);
      if (next === undefined) this.values.delete(id);
      else this.values.set(id, next);
    };
    for (const [id, what, text, size = 0] of turns) {
      if (what === "full") {
        this.full = now;
      } else if (what === "lost") {
        while (this.first < this.end) this.forget();
        this.first = ++this.end;
      } else if (what === "present") {
        const present = new Map<number, boolean>(JSON.parse(text!));
        for (const id of this.values.keys()) {
          if (!present.get(id)) this.connected.delete(id);
          if (!present.has(id)) replace(id);
        }
      } else if (what === "came") {
        this.connected.set(id, new Replies(id, text!));
        replace(id, null);
      } else if (what === "sent") {
        let value: unknown;
        try { value = frozen(text!); } catch {
          heard.released += size;
          continue;
        }
        while (this.first < this.end && (this.end - this.first >= LIMIT || this.size + size > this.space)) this.forget();
        const message = { id, value, size };
        this.messages[this.end++ % LIMIT] = message;
        this.size += size;
        replace(id, message);
      } else {
        this.connected.delete(id);
        if (what === "went") replace(id);
      }
    }
    return heard;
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
    for (const [id, last] of this.values) visitors.push(Object.freeze({ id, value: last?.value ?? null, sent: Object.freeze(sent.get(id) ?? empty) }));
    for (const [id, list] of sent) if (!this.values.has(id)) visitors.push(Object.freeze({ id, value: list.at(-1), sent: Object.freeze(list) }));
    if (sent.size) this.clear = true;
    return Object.freeze({ link, visitors: Object.freeze(visitors) });
  }
}
