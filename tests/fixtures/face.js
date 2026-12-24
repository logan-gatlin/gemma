export default {
  inputs: { gain: input(number(), 0.25) },
  display(context) {
    const options = { format: "percentage", min: 0, max: 1, height: 72, header: 28 };
    return [instruments.numberFace(context, "gain", options, (p, reading) => {
      p.well(0, 0, p.width, p.height);
      p.text(14, 21, "GAIN", instruments.low, 13, "start");
      const { center, text, unit, color } = reading;
      p.text(p.width - 14, center + 7, text + unit, color, 22, "end");
    })];
  },
};
