export default class Given {
  static meta = { name: "Given" };
  value?: unknown;
  execute() { return { value: this.value }; }
}
