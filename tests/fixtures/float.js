import { input, number } from "@gemma/core";
import { assemble, drawing, pieces } from "@gemma/graphics";

export default {
  name: "Float",
  inputs: { elements: pieces(), phase: input(number(), 0), height: input(number(), 20) },
  outputs: { drawing: drawing(), elements: pieces() },
  execute({ inputs: { elements, phase, height } }) {
    if (elements === null || phase === null || height === null) return null;
    const floating = elements.map(element => {
      const [x, y] = element.position;
      return { ...element, position: [x, y + height * Math.sin(phase + x / 100)] };
    });
    return { drawing: assemble(floating), elements: floating };
  },
};
