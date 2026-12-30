import { all, gp, signal } from "@gemma/core";

export default class {
  static meta = { name: "Forecast" };
  day = 0;
  static test = 'args address:string; fields day:number; in day; out text:string';
  constructor(address = "http://localhost:8000/forecast") {
    this.address = address;
  }
  display() {
    return gp.text(all().outputs[0]?.text ?? "").onPress({});
  }
  async execute([{ day }]) {
    const response = await fetch(`${this.address}?day=${day}`, { signal: signal() });
    if (!response.ok) throw Error(`The server answered ${response.status}`);
    return [{ text: await response.text() }];
  }
}
