import { field, knob, plate, row } from "@gemma/ui";

type Result = {
  /** The number on the node. */
  value: number | null;
};

export default class NumberValue {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M7 2 5 16M13 2l-2 14M3 6h13M2 12h13"/>
    </svg>`,
    name: "Number",
    description: "A number that you set", tags: ["scalar", "constant", "value", "type", "parameter", "fixed", "knob", "slider", "input"],
  };
  value = 0;

  execute(): Result[] {
    return [{ value: this.value }];
  }

  display() {
    return plate(row(knob("value"), field("value", { label: "" }).width(123).height(43).fontSize(22)));
  }
}
