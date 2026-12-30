export default class {
  static meta = { name: "Save text" };
  static test = 'args file:string; in text:string save:number; out saved:number';
  saved = null;
  constructor(file = "notes.txt") {
    this.file = file;
  }
  async execute([{ text, save }]) {
    if (this.before !== undefined && save !== this.before) {
      await Bun.write(this.file, text ?? "");
      this.saved = save;
    }
    this.before = save;
    return [{ saved: this.saved }];
  }
}
