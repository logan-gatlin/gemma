export default class Given {
  static meta = { name: "Given" };
  value: unknown = 0;
  execute() { return [{ value: this.value }]; }
}
