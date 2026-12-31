import { rises, runKey } from "@gemma/core/internal.ts";

type Given = { readonly start?: boolean; readonly reset?: boolean };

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

  key(port: "start" | "reset", on: boolean | undefined, width: number) {
    return runKey(port, this.down || !!on, width, held => this.press(held)).ports({ input: port });
  }
}

export class Transport {
  start = new Button();
  reset = new Button();
  private before?: boolean;

  read(given: Given) {
    const pressed = this.start.read() || rises(given, { start: this.before }, "start");
    this.before = given.start;
    return { held: this.start.down || given.start, pressed, reset: this.reset.read() || this.reset.down || given.reset };
  }

  display(given: Given, width: number) {
    return [this.start.key("start", given.start, width), this.reset.key("reset", given.reset, width)];
  }
}
