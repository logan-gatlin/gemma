import { gp, instruments, ui } from "@gemma/core";

const { amber, dim, low, mint } = instruments;
export const width = 212;
export const tall = 34;
const name = 50;

const screen = paint => instruments.face(width, name, p => {
  p.well(0, 0, width, name);
  paint(p);
});

const pair = (p, above, below, color, other) => {
  p.text(width / 2, 22, above, color, 14, "middle", width - 20);
  p.text(width / 2, 39, below, other, 12, "middle", width - 20, false);
};

export function plate([above, below], { asked, none = "Nothing learned" } = {}) {
  const said = screen(p => {
    if (below) pair(p, above, below, mint, low);
    else p.text(width / 2, name / 2 + 5, above || none, above ? mint : dim, 14, "middle", width - 20);
  });
  if (!asked) return ui.fixed(width, name, said);
  const ask = screen(p => pair(p, ...asked, amber, amber));
  return ui.fixed(width, name, gp.div().relative().size(width, name).child(said)
    .child(ask.absolute().inset(0).opacity(0).armed({ opacity: 1 })));
}

export function parted(control) {
  const at = control.indexOf(" on ");
  return at < 0 ? [control] : [control.slice(0, at), control.slice(at + 4)];
}

export function learn(binding, { wide = width, wish, locked = false } = {}) {
  const cap = color => instruments.keycap(false, color);
  const key = gp.row().absolute().inset(0).justifyCenter().child(cap(locked ? "#a9b1b2" : "#efeee6"));
  if (!locked) key.child(cap(amber).opacity(0).armed({ opacity: 1 }));
  key.child(gp.text("Learn").weight(600).fontSize(13).color(locked ? "#6c777b" : instruments.ink));
  if (locked) key.cursor("OperationNotAllowed");
  else key.cursor("pointer").onPress(ui.learn(binding, wish)).hover({ opacity: 0.93 }).active({ inset: { top: "2px", bottom: "-2px" } });
  return ui.fixed(wide, tall, gp.div().relative().sizeFull().child(key));
}
