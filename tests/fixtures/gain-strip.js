components.GainStrip = ({ max }, { ports, config, accent }) => {
  const gain = ports.gain.connected ? ports.gain.value : config.gain;
  const meter = gp.canvas(({ draw, width, height }) => {
    draw.rect(0, 0, width, height, { radius: 5, fill: "#171b22" });
    if (typeof gain === "number") {
      const fraction = Math.max(0, Math.min(1, gain / max));
      draw.rect(0, 0, width * fraction, height, { radius: 5, fill: accent });
    }
  })
    .cursor("ew-resize")
    .onDrag(ui.slide("gain", { min: 0, max, step: 0.05 }));

  return ui.column([
    ui.ports(ui.field(meter, { label: "Gain" }), { input: "gain" }),
    ui.readout(ui.output("result"), { label: "Result" }),
  ]);
};

numberProfiles.finePercent = {
  ...numberProfiles.percentage,
  step: (value, direction) => value + direction / 1000,
};
