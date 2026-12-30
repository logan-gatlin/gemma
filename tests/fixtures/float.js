import { assemble } from "@gemma/graphics";

export default class Float {
  phase = 0;
  height = 20;
  static test = 'fields phase:number height:number; in elements:@graphics/text-layout.textPieces phase height; out drawing:@graphics/paint.drawing elements:@graphics/text-layout.textPieces';
  execute(given) {
    return given.map(({ elements, phase, height }) => {
      if (elements === null || phase === null || height === null) return { drawing: null, elements: null };
      const floating = elements.map(element => {
        const [x, y] = element.position;
        return { ...element, position: [x, y + height * Math.sin(phase + x / 100)] };
      });
      return { drawing: assemble(floating), elements: floating };
    });
  }
}
