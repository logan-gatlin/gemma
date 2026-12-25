import { array, input, instruments, number, output, ui } from "@gemma/core";

const columns = 30;

function chart(counts) {
  return instruments.screen(90, ({ draw, note, width, height }) => {
    if (!counts) return note("—");
    const most = Math.max(...counts), wide = (width - 12) / columns;
    counts.forEach((count, i) => {
      const high = (height - 12) * (count / most);
      const x = 6 + i * wide, y = height - 6 - high;
      draw.rect(x, y, wide - 1, high, { fill: instruments.mint });
    });
  });
}

export default {
  name: "Spread",
  description: "The average of many numbers, and how often each size comes",
  accent: "#7fd8b4",
  inputs: { numbers: input(array(number()), null, "The numbers to average.") },
  outputs: { average: output(number(), "The sum divided by the count.") },
  execute({ inputs: { numbers } }) {
    if (!numbers?.length) return null;
    let sum = 0;
    for (const number of numbers) sum += number;
    return { average: sum / numbers.length };
  },
  preview({ inputs: { numbers } }) {
    if (!numbers?.length) return null;
    let least = Infinity, most = -Infinity;
    for (const number of numbers) {
      least = Math.min(least, number);
      most = Math.max(most, number);
    }
    const counts = Array(columns).fill(0);
    for (const number of numbers) {
      const share = (number - least) / (most - least || 1);
      counts[Math.min(columns - 1, Math.floor(share * columns))]++;
    }
    return counts;
  },
  display({ output, preview }) {
    return [
      ui.ports(chart(preview), { input: "numbers" }),
      ui.ports(ui.readout(output("average")), { output: "average" }),
    ];
  },
};
