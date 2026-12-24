function relays(pathPoint, glow) {
  function windowValue(p, x, y, width, value, selected = false) {
    const { short, tone, amber } = instruments;
    p.well(x, y - 16, width, 32);
    if (Number.isFinite(value)) p.number(value, { x: x + 7, y, width: width - 14, size: 13, color: tone(value) });
    else p.text(x + width / 2, y + 5, short(value), tone(value), 15, "middle", width - 12);
    if (selected) p.line(x + 9, y + 11, x + width - 9, y + 11, amber, 1.6);
  }

  function datum(p, value, { x, y, width, size, color, digits }) {
    const { short, tone, dim } = instruments;
    if (Number.isFinite(value)) return p.number(value, { x, y, width, size, digits, color: color ?? tone(value) });
    const name = short(value, 24), type = size * (0.54 * size * name.length > width ? 0.64 : 0.9);
    p.text(x + width, y + type * 0.36, name, value == null ? color ? color + "80" : dim : color ?? tone(value), type, "end", width);
  }

  function mount(slot, inputs, outputs = {}, roles = {}) {
    let part = slot;
    for (const [input, y] of Object.entries(inputs))
      part = ui.ports(part, { input, at: y / slot.height, ...(roles[input] && { role: roles[input] }) });
    for (const [output, y] of Object.entries(outputs)) part = ui.ports(part, { output, at: y / slot.height });
    return part;
  }

  function post({ draw }, x, y, r = 5) {
    draw.circle(x, y, r + 1, { fill: "#34332f", shadow: { y: 1.4, blur: 2, color: "#11111170" } });
    draw.circle(x, y, r, { fill: gp.linear("#ffe4a9", "#a06a2e") });
    draw.circle(x, y, r * 0.55, { fill: gp.linear("#87542b", "#edc280") });
  }

  function blade(p, x, y, tx, ty) {
    p.line(x, y + 2, tx, ty + 2, "#171c2060", 9);
    p.line(x, y, tx, ty, "#464e50", 9);
    p.line(x, y - 0.7, tx, ty - 0.7, "#a0a7a9", 7);
    p.line(x, y - 2, tx, ty - 2, "#f3f6f0", 2.5);
    post(p, tx, ty, 3.5);
    post(p, x, y, 6.5);
  }

  function memory(input, output) {
    const height = 54;
    return instruments.plate(height, p => {
      const y = p.input(height / 2);
      p.output(y);
      p.opening(0, 0, 212, height);
      p.tape(1, 5, 210, height - 10);
      let tear = "";
      for (let dash = 15; dash < height - 15; dash += 5) tear += `M106 ${dash}v2.4`;
      p.path(tear, "#a39d89", 1);
      for (const [x, value] of [[12, input], [116, output]])
        datum(p, value, { x, y, width: 80, size: 20, color: "#2b2822" });
      p.lip(0, 0, 212, height, { ends: 14 });
    });
  }

  function sampler(input, high, stored) {
    const { face } = instruments;
    const width = 176, height = 118, live = 19, slip = 88, left = 30;
    const printer = face(width, height, p => {
      const { draw, line } = p, { linear } = gp;
      const [x0, x1] = [left + 9, width - 9], column = x1 - 8;
      p.well(0, 0, width, 2 * live);
      const figure = { x: x0 + 8, width: column - x0 - 8, size: 22, digits: 10 };
      datum(p, input, { ...figure, y: live });
      p.lamp(12, slip, high, 6);

      p.opening(left, 48, width - left, 24);
      draw.rect(left + 3, 50, width - left - 6, 17, { radius: 4, fill: linear("#4a5559", "#0b1012") });
      line(left + 8, 54, width - 8, 54, "#93a0a333", 2);
      const y0 = 62, y1 = instruments.travel("paper", stored == null ? 69 : 112);
      const sheet = (dx, dy) => {
        let d = `M${x0 + dx} ${y0 + dy}H${x1 + dx}V${y1 + dy}`;
        for (let x = x1, up = true; x > x0 + 0.1; x -= (x1 - x0) / 30, up = !up)
          d += `L${pathPoint(x - (x1 - x0) / 30 + dx, y1 + dy - (up ? 2.6 : 0))}`;
        return d + "Z";
      };
      draw.path(sheet(0.6, 2.2), { fill: "#0b101330" });
      draw.path(sheet(0, 0.8), { fill: "#8f8b78" });
      draw.path(sheet(0, 0), { fill: "#f6f3e6" });
      draw.rect(x0, y0, x1 - x0, 9, { fill: linear("#2b282280", "#2b282200") });
      const print = slip + y1 - 112;
      if (stored != null && print >= y0 + 11) datum(p, stored, { ...figure, y: print, color: "#2b2822" });
      p.lip(left, 48, width - left, 24);
    });
    return mount(ui.fixed(width, height, printer), { value: live, trigger: slip }, { value: slip });
  }

  function calculation({ a, b, sign = "", unary = false, result, fault, format }, { width = 212 } = {}) {
    const { face, amber, mint, low, dim } = instruments;
    const pitch = fieldSize.height + spacing.normal, rows = [19, 19 + pitch], rule = 74, total = 99, height = 124;
    const right = width - 12;
    const register = face(width, height, p => {
      const { line, text } = p;
      p.well(0, 0, width, height);
      line(12, rule, right, rule, dim, 1.4);
      const figure = { x: 58, width: right - 58, size: 18, digits: 10 };
      p.number(a, { ...figure, y: rows[0], color: mint });
      if (!unary) p.number(b, { ...figure, y: rows[1], color: mint });
      const caret = sign === "^";
      text(12, rows[unary ? 0 : 1] + (caret ? 11 : 6), sign, amber, caret ? 25 : sign.length > 1 ? 15 : 20, "start");
      if (fault) text(right, total + 5, fault, low, 14, "end", right - 12);
      else p.number(result, { x: 12, width: right - 12, y: total, size: 28, digits: 10, format, color: mint });
      const h = instruments.travel("shutter", unary ? 32 : 0);
      if (h > 0.5) p.shutter(3, rows[1] - 16, width - 6, h);
    });
    return mount(ui.fixed(width, height, register), { a: rows[0], b: rows[1] }, { value: total },
      { b: unary ? "optional" : "required" });
  }

  function vise(p, y, open) {
    const { draw, path } = p, { linear } = gp, tall = 46, travel = 16 * open;
    for (const side of [-1, 1]) {
      const at = x => 106 + side * x, wall = at(103), jaw = at(65 + travel), back = at(78 + travel);
      p.rod(wall, y, back, y, 11, "steel", { shadow: false });
      let thread = "";
      for (let x = 101; x > 78 + travel; x -= 3) thread += `M${at(x)} ${y - 5}L${at(x - 1.5)} ${y + 5}`;
      path(thread, "#39454ab0", 1);
      const left = Math.min(jaw, back);
      draw.rect(left, y - tall / 2, 13, tall, { radius: 2, fill: "#39454a", shadow: { y: 2, blur: 3, color: "#00000090" } });
      draw.rect(left + 0.7, y - tall / 2 + 0.7, 11.6, tall - 1.4, { radius: 1.6, fill: linear("#f9fcfb", "#7d8a8e") });
      let teeth = `M${jaw} ${y - tall / 2 + 3}`;
      for (let i = 0; i < 8; i++) teeth += `l${-side * 3.4} 2.5l${side * 3.4} 2.5`;
      draw.path(teeth + "Z", { fill: "#aab5b8" });
      draw.path(teeth, { stroke: "#39454a", strokeWidth: 0.8 });
      draw.rect(Math.min(wall, wall - side * 9), y - 15, 9, 30, { radius: 1.5, fill: linear("#ffedbf", "#a4702f") });
    }
  }

  function latch(context) {
    const { sample, face, amber, mint, travel } = instruments;
    const width = 212, height = 114, feed = 17, grip = 83;
    const enabled = sample(context, "enabled") === true, driven = context.ports.enabled.connected;
    const open = travel("jaws", enabled ? 1 : 0), live = enabled && context.ports.value.connected;
    const panel = face(width, height, p => {
      const { draw } = p, { linear } = gp;
      p.opening(0, 52, width, 62);
      draw.rect(88, 30, 36, 28, { fill: "#0e1416" });
      draw.rect(88, 30, 1, 23, { fill: "#5e686b" });
      draw.rect(123, 30, 1, 23, { fill: "#5e686b" });
      p.well(0, 0, width, 2 * feed);
      datum(p, context.ports.value.value, { x: 12, y: feed, width: width - 24, size: 18 });
      for (const y of [38, 46]) draw.path(`M99 ${y}h14l-7 6Z`, { fill: live ? mint : "#39474b" });
      draw.rect(46, grip - 20, 120, 40, { radius: 3, fill: "#39454a", shadow: { y: 2, blur: 3, color: "#00000090" } });
      draw.rect(47, grip - 19, 118, 38, { radius: 2, fill: linear("#0b1518", "#1a2c30") });
      datum(p, context.output("value"), { x: 54, y: grip, width: 104, size: 24, color: live ? mint : amber });
      vise(p, grip, open);
    });
    const screen = gp.div().sizeFull().child(panel);
    if (!driven) screen.cursor("pointer").onPress(ui.flip("enabled"));
    return mount(ui.fixed(width, height, screen), { value: feed, enabled: grip }, { value: grip });
  }

  function selector({ ports, output }, names, active, latched, read) {
    const { face, plate, ink, amber } = instruments;
    const pitch = 36, height = (names.length + 1) * pitch;
    const row = i => (i + 1.5) * pitch;
    const tap = row((names.length - 1) / 2);
    const locked = ports.index.connected, index = ports.index.value;
    const position = names.indexOf(active);
    const number = locked ? (index == null ? null : Number(index)) : position < 0 ? null : position;
    const header = plate(pitch, p => {
      p.well(0, 3, 96, 30);
      p.number(number, { x: 7, width: 82, format: locked && Number.isFinite(index) ? "default" : "integer" });
    }, 96);
    const inputs = names.map(name => {
      const field = plate(pitch, p => windowValue(p, 0, pitch / 2, 96, read(name), name === active), 96);
      return ui.ports(field, { input: name });
    });
    const rail = face(52, height, p => {
      const x = 32, top = pitch, bottom = row(names.length - 1);
      const paint = "#626c6f";
      p.text(x, 17, locked ? "Locked" : "Auto", locked || latched ? paint : ink, 11);
      if (!locked && !latched) p.line(x - 11, 21, x + 11, 21, amber, 2);
      p.line(x, tap, 52, tap, paint, 3);
      p.line(x, top, x, bottom, "#edf0ed", 8);
      p.line(x, top - 1, x, bottom - 1, "#515a5e", 7);
      p.line(x, top, x, bottom, "#252d2e", 4);
      names.forEach((name, i) => {
        p.line(0, row(i), 10, row(i), paint, 2.6);
        post(p, 10, row(i), 4);
      });
      const y = Math.min(bottom, instruments.travel("contact", position < 0 ? top : row(position)));
      if (y > top) blade(p, x, y, 10, y);
      p.draw.rect(x - 11, y - 9, 22, 19, { radius: nodeCorners.control + 1, fill: "#303739",
        shadow: { y: 2, blur: 3, color: "#11111170" } });
      p.draw.rect(x - 10, y - 8, 20, 15, { radius: nodeCorners.control,
        fill: gp.linear(!locked && latched ? "#ffd796" : "#fcfcf6", !locked && latched ? "#da8f37" : "#aeb6b7") });
      for (const dy of [-4, -1, 2]) {
        p.line(x - 6, y + dy + 1, x + 6, y + dy + 1, "#ffffffa0", 1);
        p.line(x - 6, y + dy, x + 6, y + dy, "#33373885", 1);
      }
    });
    if (locked) rail.cursor("OperationNotAllowed").onPress(ui.action("slide"));
    else rail.cursor("ns-resize").onDrag(ui.action("slide"));
    const out = plate(2 * pitch, p => windowValue(p, 0, p.output(1.5 * pitch), 64, output("value")), 64);
    return ui.row([
      ui.column([ui.ports(header, { input: "index" }), ...inputs], { gap: "joined" }),
      ui.fixed(52, height, rail),
      ui.ports(out, { output: "value" }),
    ], { gap: "joined", align: "center" });
  }

  function equality(result) {
    const { plate, mint, tint } = instruments;
    const height = 2 * fieldSize.height + spacing.normal, y = height / 2;
    const a = fieldSize.height / 2, b = height - a;
    return mount(plate(height, p => {
      const { draw, path } = p, { linear } = gp;
      path(`M0 ${a}H9V${b}H0M9 ${y}H20`, "#5d686b", 1.8);
      draw.rect(20, y - 23, 79, 46, { radius: 11, fill: "#0a0d0e", shadow: p.cast(1.8) });
      draw.rect(20.8, y - 22.2, 77.4, 44.2, { radius: 10.2, fill: linear("#66727680", "#0a0d0e00") });
      draw.rect(22.2, y - 20.8, 74.6, 41.4, { radius: 8.8, fill: linear("#343e42", "#1a2123") });
      const bars = [[-6.6, -3.6, 6.6, -3.6], [-6.6, 3.6, 6.6, 3.6]];
      let hoods = "", rims = "";
      for (const [x, lit, color, sign] of [
        [40.5, result === true, mint, bars],
        [78.5, result === false, "#ff7a5e", [...bars, [-3.8, 7.8, 3.8, -7.8]]],
      ]) {
        draw.circle(x, y + 1.5, 15.4, { fill: "#07090a" });
        draw.circle(x, y + 1.5, 14.2, { fill: lit ? linear(tint(color, -0.84), tint(color, -0.62)) : linear("#0c1315", "#27333580"),
          ...glow(x, lit, color, 5, 0x90) });
        const mark = sign.map(([a, b, c, d]) => `M${x + a} ${y + 2.6 + b}L${x + c} ${y + 2.6 + d}`).join("");
        if (lit) path(mark, color + "4a", 6.2);
        path(mark, lit ? tint(color, 0.18) : "#4b5a5e", 3);
        const rim = `M${x - 16.6} ${y + 1.5}A16.6 16.6 0 0 1 ${x + 16.6} ${y + 1.5}`;
        hoods += `${rim}A17.2 17.2 0 0 0 ${x - 16.6} ${y + 1.5}Z`;
        rims += rim;
      }
      path(hoods, "#0a0d0e", 1.4, "#0a0d0e");
      path(rims, "#7f8d92", 1.2);
    }, 100), { a, b }, { value: y });
  }

  function pilot(result, op) {
    const { face, mint, low, tint } = instruments;
    const width = 212, height = 95, y = height / 2, top = 22, bottom = height - top;
    const lamp = face(width, height, p => {
      const { draw, line, path } = p, { linear } = gp, x = 141.5, r = 42, on = result === true;
      const ink = "#5d686b", bend = x - 78, lens = r - 9, weight = 2.4;
      const unary = op === "NOT", curved = op === "OR" || op === "XOR";
      const pins = unary ? [0] : [-7, 7];
      draw.circle(x, y, r, { fill: "#20272a", shadow: p.cast(1.8) });
      draw.circle(x, y, r - 0.7, { fill: linear("#fbfcf9", "#7c888c") });
      draw.circle(x, y, r - 6, { fill: linear("#4d585c", "#e4e9e8") });
      draw.circle(x, y, r - 7.4, { fill: "#07090a" });

      for (const [i, center] of [top, bottom].entries()) {
        const active = i < pins.length, end = y + (pins[i] ?? 12);
        const stop = active ? x : x - r + 2;
        path(`M-12 ${center}H${bend}L${bend + Math.abs(end - center)} ${end}H${stop}`,
          active ? ink : "#a3adaf", weight);
      }
      line(x, y, width + 12, y, ink, weight);
      draw.circle(x, y, lens, { fill: on ? linear(tint(mint, 0.6), mint) : linear("#1c2729", "#465757"),
        ...glow("gate", on, mint, 10, 0xb0) });

      const color = on ? "#12493f" : result == null ? low : "#e4eeeb";
      const mark = d => path(`M${x} ${y}${d}`, color, 2.6);
      if (unary) {
        mark("m-13-14v28l22-14z");
        draw.circle(x + 13.5, y, 4.5, { stroke: color, strokeWidth: weight });
      } else if (op === "AND") {
        mark("m-13-13h14a13 13 0 0 1 0 26h-14z");
      } else if (curved) {
        mark("m-13-13q21 0 29 13q-8 13-29 13q10-13 0-26z");
        if (op === "XOR") mark("m-18-13q10 13 0 26");
      }
      if (op != null) {
        for (const dy of pins) {
          const back = curved ? (op === "XOR" ? -18 : -13) + 5 * (1 - (dy / 13) ** 2) : -13;
          line(x - Math.sqrt(lens ** 2 - dy ** 2), y + dy, x + back, y + dy, color, weight);
        }
        line(x + (unary ? 18 : curved ? 16 : 14), y, x + lens, y, color, weight);
      }
      if (result == null) {
        const at = op == null ? y : y + 22;
        line(x - 7, at, x + 7, at, low, 2.2);
      } else draw.circle(x - 14, y - 21, 3, { fill: on ? "#ffffff" : "#ffffff50" });
    });
    return mount(ui.fixed(width, height, lamp), { a: top, b: bottom }, { value: y });
  }

  function balance(a, b, result, op) {
    const { plate, ink } = instruments;
    const passing = { "<": "<", "≤": "<=", "=": "=", "≠": "<>", "≥": "=>", ">": ">" }[op] ?? "";
    return mount(plate(98, p => {
      const { draw, line, path, text } = p, { linear } = gp;
      const x = 84, y = 88.5, stop = 0.98;
      const at = (angle, r) => pathPoint(x + r * Math.sin(angle), y - r * Math.cos(angle));
      const bezel = (inset, fill, shadow) => draw.rect(inset, inset, 168 - 2 * inset, 96.4 - 2 * inset,
        { radius: nodeCorners.display - inset, fill, ...(shadow ? { shadow } : {}) });
      bezel(0, "#0a0d0e", p.cast(1.2));
      bezel(1, linear("#5a6468", "#161c1e"));
      draw.rect(6, 6, 156, 84.4, { radius: nodeCorners.control, fill: "#0a0d0e" });
      draw.rect(7, 7, 154, 71, { radius: nodeCorners.control - 1, fill: linear("#ece7d2", "#fbf8ea") });
      const pane = (from, to) => `M${at(from, 77)}A77 77 0 0 1 ${at(to, 77)}L${at(to, 58)}A58 58 0 0 0 ${at(from, 58)}Z`;
      const split = 0.1575;
      const panes = [["<", -stop, -split], ["=", -split, split], [">", split, stop]];
      for (const [sign, from, to] of panes)
        draw.path(pane(from, to), { fill: passing.includes(sign) ? "#f7b45c" : "#8b9390" });
      path(pane(-stop, stop), "#20282b", 2.4);
      for (const angle of [-split, split])
        draw.path(`M${at(angle, 58)}L${at(angle, 77)}`, { stroke: "#20282b", strokeWidth: 2.4 });
      for (const [sign, from, to] of panes) {
        const middle = (from + to) / 2;
        text(x + 67.5 * Math.sin(middle), y - 67.5 * Math.cos(middle) + 5.5, sign, passing.includes(sign) ? "#3b2405" : "#3d4543", 16);
      }
      let minor = "", major = "";
      for (let i = -10; i <= 10; i++) {
        const angle = stop * i / 10, mark = `M${at(angle, i % 5 ? 51 : 48)}L${at(angle, 54.5)}`;
        if (i % 5) minor += mark;
        else major += mark;
      }
      path(minor, "#57564b", 0.8);
      path(major, ink, 1.5);
      const engaged = Number.isFinite(a) && Number.isFinite(b);
      let angle = -1.16;
      if (engaged) {
        const range = Math.max(1, Math.abs(a), Math.abs(b)), delta = a / range - b / range;
        angle = Math.sign(delta) * (0.33 + 0.5 * Math.min(1, Math.abs(delta)));
      }
      angle = instruments.travel("needle", angle, 300, engaged);
      const needle = (drop, color) => line(x + 14 * Math.sin(angle), y - 14 * Math.cos(angle) + drop,
        x + 57 * Math.sin(angle), y - 57 * Math.cos(angle) + drop, color, 2.6);
      needle(2.6, "#0b101338");
      needle(0, "#d3260f");
      draw.rect(7, 7, 154, 9, { radius: nodeCorners.control - 1, fill: linear("#060b0db0", "#060b0d00") });
      const edge = "M7 75a3 3 0 0 0 3 3H60Q66 78 68 74Q72 66 84 66T100 74Q102 78 108 78H158a3 3 0 0 0 3-3";
      draw.path(edge + "V86.4a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3Z", { fill: "#1b2224" });
      draw.path(edge, { stroke: "#7f8c90", strokeWidth: 1 });
      p.screw(x, 83.5, 4.8);
      p.lamp(191, 49, result, 11);
    }), { a: 23, b: 75 }, { value: 49 });
  }
  return { mount, memory, sampler, calculation, latch, selector, equality, pilot, balance };
}
