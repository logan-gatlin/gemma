import { array, number, output, ui, setting, string } from "@gemma/core";

const rowsOf = text => text.split("\n").map(row => row.trim());

export default {
  name: "Numbers",
  description: "A list of numbers, one in every line",
  settings: {
    text: setting(string(), "3\n1\n2", "", { check(text) {
      const rows = rowsOf(text), wrong = rows.findIndex(row => Number.isNaN(Number(row)));
      if (wrong < 0) return;
      throw { message: `“${rows[wrong]}” is no number`, place: [wrong + 1, 1] };
    } }),
  },
  outputs: { numbers: output(array(number()), "The numbers, from the top.") },
  execute({ config }) {
    return { numbers: rowsOf(config.text).filter(Boolean).map(Number) };
  },
  display: () => [
    ui.ports(ui.textEditor("text", { page: { rows: 4 } }), { output: "numbers" }),
  ],
};
