import { input, instruments, number, output, ui } from "@gemma/core";
import { report } from "@gemma/core/internal.ts";

function isPrime(n) {
  for (let i = 2; i * i <= n; i++) if (n % i === 0) return false;
  return true;
}

function bar(part) {
  return instruments.screen(26, ({ draw, width, height }) => {
    draw.rect(6, 6, (width - 12) * part, height - 12, { fill: "#ffb45f" });
  });
}

export default {
  name: "Primes",
  description: "The prime number at a place in the row of all prime numbers",
  accent: "#c9a6ff",
  inputs: {
    place: input(number({ step: 1000 }), 200000, "Which one. The first is 2, the second is 3."),
  },
  outputs: { prime: output(number(), "The prime number at this place.") },
  restart: ["place"],
  async execute({ place }) {
    if (place === null || place < 1) return null;
    let found = 0, n = 1;
    while (found < place) {
      n++;
      if (!isPrime(n)) continue;
      found++;
      if (found % 1000 === 0) report({ part: found / place });
    }
    return { prime: n };
  },
  display({ busy, outputs }, { part = 0 }) {
    const face = busy ? bar(part) : ui.readout(outputs.prime ?? "—");
    return [
      ui.ports(face, { output: "prime" }),
      ui.number("place", { min: 1, max: 5000000 }),
    ];
  },
};
