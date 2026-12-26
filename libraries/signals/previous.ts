import { any, input, instruments, node, output, ui, type Port, union, array, typeOf } from "@gemma/core";

const width = 212, height = 54, y = height / 2;

interface Film { readonly ports: { readonly value: Port }; readonly outputs: { readonly previous: unknown } }
const film = ({ ports: { value }, outputs }: Film) => instruments.face(width, height, p => {
  p.opening(0, 0, width, height);
  p.tape(1, 5, width - 2, height - 10);
  let tear = "";
  for (let dash = 15; dash < height - 15; dash += 5) tear += `M${width / 2} ${dash}v2.4`;
  p.path(tear, "#a39d89", 1);
  for (const [x, frame] of [[12, value.value], [116, outputs.previous]] as const)
    p.value(frame, { x, y, width: 80, size: 20, color: "#2b2822", shape: value.shape });
  p.lip(0, 0, width, height, { ends: 14 });
});

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 2.5h15v13h-15ZM4 5v0M8 5v0M12 5v0M4 13v0M8 13v0M12 13v0M14.5 5v0M14.5 13v0"/>
    <path d="M12 9H6M8 7 6 9l2 2"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Previous", description: "The value from before the last change",
  tags: ["last", "before", "earlier", "old", "past", "history", "delta", "memory", "change", "difference", "moment ago"],
  remembers: true,
  inputs: { value: input(union(any(), array(any())), null, "The value to watch.") },
  outputs: () => ({ previous: output(typeOf("value"), "What the value was before its last change.") }),
  execute({ previous, changed }) {
    return { previous: (changed("value") ? previous?.inputs.value : previous?.outputs.previous) ?? null };
  },
  display: context => [instruments.mount(ui.fixed(width, height, film(context)), { value: y }, { previous: y })],
});
