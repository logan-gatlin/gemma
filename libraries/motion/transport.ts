import { rises, runKey } from "@gemma/core/internal.ts";

type Given = { readonly start?: boolean | null; readonly reset?: boolean | null };

export class Button {
  down = false;
  pressed = false;

  read() {
    const { pressed } = this;
    this.pressed = false;
    return pressed;
  }

  press(held: boolean) {
    if (held && !this.down) this.pressed = true;
    this.down = held;
  }

  key(port: "start" | "reset", on: boolean | null | undefined, width: number) {
    return runKey(port, this.down || !!on, width, held => this.press(held)).ports({ input: port });
  }
}

export class Transport {
  start = new Button();
  reset = new Button();
  before: (boolean | null | undefined)[] = [];

  read(count: number) {
    const start = this.start.read(), reset = this.reset.read() || this.reset.down;
    this.before.length = count;
    return (given: Given, index: number) => {
      const pressed = start || rises(given, { start: this.before[index] }, "start");
      this.before[index] = given.start;
      return { held: this.start.down || given.start, pressed, reset: reset || given.reset };
    };
  }

  display(given: Given, width: number) {
    return [this.start.key("start", given.start, width), this.reset.key("reset", given.reset, width)];
  }
}
