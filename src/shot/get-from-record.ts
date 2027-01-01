import GetFromRecord from "../../libraries/data/get-from-record.ts";

export default class<T> extends GetFromRecord<T> {
  display(row: { data?: T }, result?: ReturnType<GetFromRecord<T>["execute"]>) {
    const path = this.picks[0]?.path ?? [];
    this.place = path.slice(0, path.at(-2) === true ? -2 : -1);
    this.top = typeof path[0] === "number" ? path[0] - 1 : path[0] === true ? 2 : 0;
    return super.display(row, result);
  }
}
