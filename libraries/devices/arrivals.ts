import type { Table } from "@gemma/core";
import { deliver } from "@gemma/core/internal.ts";

export class Changes {
  initial: Table<unknown>[] = [];
  private events = new Map<number, Map<number, Table<unknown>>>();

  add(at: number, index: number, value: Table<unknown>) {
    let event = this.events.get(at);
    if (!event) this.events.set(at, event = new Map());
    event.set(index, value);
  }

  send<T extends Table<unknown>>(rows: T[], ...ports: string[]) {
    const current = this.events.size ? rows.map((row, i) => this.initial[i] ?? row) : [];
    deliver("arrived", [...this.events.keys()].sort((a, b) => a - b).map(at => {
      for (const [index, value] of this.events.get(at)!) current[index] = value;
      return Object.fromEntries(ports.map(port => [port, current.map(row => row[port])]));
    }));
    return rows;
  }
}
