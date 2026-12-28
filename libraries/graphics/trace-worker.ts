import type { Door } from "@gemma/core";
import { trace, type Levels, type Traced } from "./follow-edges.ts";

export interface Order extends Levels { readonly id: number }
export type Answer = { readonly id: number } & ({ readonly found: Traced; readonly fault?: undefined } | { readonly found?: undefined; readonly fault: string });
type Desk = Door<Answer, Order & { readonly port?: Desk }>;
declare const self: Desk;

function listen(port: Desk) {
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    const { id, ...levels } = data;
    try {
      const found = trace(levels);
      port.postMessage({ id, found }, [found.knots.buffer, found.ends.buffer]);
    } catch (error) {
      port.postMessage({ id, fault: String(error) });
    }
  };
}
listen(self);
