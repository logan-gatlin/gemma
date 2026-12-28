import { array, output, type Kind } from "@gemma/core";
import { deliver } from "@gemma/core/internal.ts";

export const arrivals = <T>(kind: Kind<T>, what: string) => output(array(kind), `Every ${what} since the last picture, in order.`);
export const latest = <T>(arrived: readonly T[], previous: T | null | undefined, port = "value") => {
  deliver("arrived", arrived.map(value => ({ [port]: value })));
  return arrived.at(-1) ?? previous ?? null;
};
