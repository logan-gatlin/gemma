import { name, version } from "../../release/version.js";
import { html } from "../site/docs/card.js";
import { bud } from "../site/flower.js";
import { face } from "./faces.js";
import { canvas, opened } from "./graph.js";
import { at, families, homes, logo, text } from "./kinds.js";
import { verified } from "./verify.js";
import { plugs } from "./plugs.js";

const project = name => opened(at("website/make/projects", name), name, "project");
const named = body => body.replaceAll(/(["(])prints\//g, "$1docs/prints/").replace(/<g class="cable"[^]*?<\/g>/g, all => all.replace(/ d="[^"]*"/g, path => path.replace(/\d+\.\d+/g, n => Math.round(n * 10) / 10)));

async function drawn(name, files, wrong) {
  const { example, positions } = project(name), checked = await verified(example.files);
  if (checked) Object.assign(example, checked, { files: { ...example.files, ...checked.files } });
  const { shelf, files: own, signatures, nodes, groups, cables, time } = example;
  const made = await face({ source: shelf["workspace.json"], nodes, groups, cables, files: own, signatures, time, positions });
  const errors = [...Object.values(made.cards ?? {}).map(card => card.error), ...Object.values(made.wrong ?? {}).flatMap(ports => Object.values(ports))].filter(Boolean);
  if (made.problem || made.faults || errors.length) {
    wrong.push(...[made.problem, ...Object.values(made.faults ?? {}), ...errors].filter(Boolean).map(said => `The project "${name}" has no picture: ${said.message ?? said}`));
    return { example, made: {} };
  }
  for (const [print, bytes] of Object.entries(made.pictures)) files.set("docs/prints/" + print, { text: Buffer.from(bytes, "base64") });
  return { example, made };
}

export async function page(files = new Map(), wrong = []) {
  const [wave, live, { rings, defs, jack }] = await Promise.all([drawn("wave", files, wrong), drawn("petals", files, wrong), plugs()]), count = name => project(name).example.nodes.length;
  files.set("docs/art/jack.svg", { text: jack });
  const fills = {
    icon: logo(), bud: bud(families.map(({ id }) => id)),
    nodes: homes.size, fall: count("fall"), tide: count("tide"), latest: `${version}, ${name}`,
    wave: `<div class="floor" data-cables='${JSON.stringify(wave.example.cables.map(({ from, to }) => [from.node, from.port, to.node, to.port]))}'>${named(html(canvas(wave.made)))}</div>`,
    live: `<figure class="floor" id="petals">${named(html(canvas(live.made)))}</figure><script type="application/json">${JSON.stringify({ ...live.example, id: "petals" }).replaceAll("<", "\\u003c")}</script>`, defs: rings + defs,
  };
  return text(at("website/site/index.html")).replace(/(<(\w+)(?: class="\w+")? data-fill="(\w+)"[^>]*>)/g, (open, _, tag, key) => open + fills[key]);
}
