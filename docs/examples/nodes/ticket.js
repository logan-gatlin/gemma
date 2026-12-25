import { gp, input, output, string, ui } from "@gemma/core";

const ink = "#2b3438", faint = "#7b8584";

const arrow = `<svg viewBox="0 0 18 40" fill="none" stroke="white" stroke-width="2.4">
  <path d="M9 3v32M3 28l6 7 6-7"/>
</svg>`;

function line(word, place) {
  const name = gp.text(place ?? "—").fontFamily("Noto Sans").fontSize(17);
  return gp.div()
    .child(gp.text(word).fontSize(11).color(faint))
    .child(name.color(ink).truncate());
}

function ticket(from, to) {
  const places = gp.div().flex1().minWidth(0).padding(12, 0)
    .children([line("From", from), line("To", to)]);
  const stub = gp.div().size(44, "100%").center().rounded(8).bg("#e2574c")
    .child(gp.svg(arrow, { width: 18, height: 40 }));
  return gp.row().sizeFull().rounded(8).bg("#fffdf3").children([places, stub]);
}

export default {
  name: "Ticket",
  description: "Write a journey as one sentence",
  accent: "#e2574c",
  inputs: {
    from: input(string(), "Leeds", "Where the journey begins."),
    to: input(string(), "Bergen", "Where it ends."),
  },
  outputs: { journey: output(string(), "Both places in one sentence.") },
  execute({ inputs: { from, to } }) {
    if (!from || !to) return null;
    return { journey: `From ${from} to ${to}` };
  },
  display({ ports }) {
    const face = ticket(ports.from.value, ports.to.value);
    return [
      ui.ports(ui.fill({ height: 108 }, face), { output: "journey" }),
      ui.textLine("from"),
      ui.textLine("to"),
    ];
  },
};
