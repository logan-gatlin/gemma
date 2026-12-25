export default {
  display() {
    const [live, held, contacts, rail] = ["Live", "Held", "Contacts", "Rail"].map(name => ui.field(gp.text(name)));
    const samples = ui.column([live, held], { gap: "tight" });
    const selector = ui.row([contacts, rail], { gap: "joined" });
    return [samples, selector];
  },
};
