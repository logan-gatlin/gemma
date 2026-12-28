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

const empty = Object.freeze([]);
export class Visitors {
  readonly connected = new Set<number>();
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
        const present = new Map<number, boolean>(JSON.parse(text!));
        this.connected.clear();
        for (const id of this.values.keys()) if (!present.has(id)) this.values.delete(id);
        for (const [id, online] of present) {
          if (online) this.connected.add(id);
          if (!this.values.has(id)) this.values.set(id, null);
        }
      } else if (what === "came") {
        this.connected.add(id);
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
