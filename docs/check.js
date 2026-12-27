import { prepare } from "../website/make/build.js";
import { docs } from "../website/make/docs.js";
import { example, languageOf, sourceOf, staged } from "../website/make/examples.js";
import { ask } from "../website/make/kit.js";
import { contents, pages as gathered } from "./pages.js";

const waiting = new Map([
  ["Swatch", "complete records"],
  ["Triangle", "complete records"],
  ["Pair", "complete records"],
  ["Test tone", "complete records"],
  ["Seal", "complete records"],
  ["Lettering", "complete records"],
  ["Page level", "addresses"],
  ["Drag point", "addresses"],
  ["Hold middle C", "waiting"],
  ["Record values", "waiting"],
]);

const pages = gathered(), index = pages.get("index"), faults = new Set(prepare());
if (faults.size) throw new Error([...faults].join("\n"));
for (const said of await docs(new Map())) faults.add(said);
const listed = contents(index).flatMap(({ pages }) => pages.map(({ slug }) => slug));
const fault = (page, line, said) => faults.add(`docs/${page.slug}.md, line ${line}: ${said}`);
for (const slug of listed) if (!pages.has(slug)) fault(index, 1, `there is no page ${slug}`);
for (const page of pages.values()) if (page !== index && !listed.includes(page.slug)) fault(index, 1, `leaves out ${page.slug}`);

const script = new Bun.Transpiler({ loader: "js" });
const chosen = { "Read text": { file: "" }, Sequence: { file: "" }, "Add line": { file: "" }, "Live camera": { source: "" }, Projector: { target: "" } };
let checked = 0;
for (const page of pages.values()) {
  if (!page.title || !page.lead) fault(page, 1, "needs a title and a sentence below it");
  for (const { name, said, line, to, told } of page.parts.flatMap(({ rows }) => rows)) {
    if (!name && !to) fault(page, line, `${said} is no name in code: write it as text`);
    if (!told && !to) fault(page, line, `${said} has no sentence`);
  }
  for (const block of page.fences) {
    const { line } = block, language = languageOf(block);
    const code = sourceOf(block);
    try {
      if (language === "json") {
        const value = JSON.parse(code);
        if (page.slug === "shots") ask("shots", code);
        else if (value.nodes) ask("sheet", code, value.main ? "setup" : "project");
        checked++;
      }
      if (!["js", "wgsl"].includes(language)) continue;
      if (staged(block)) {
        await example(block, {}, true);
        checked++;
        continue;
      }
      const js = language === "js", name = js ? /\bname:\s*"([^"]+)"/.exec(code)?.[1] : /\bfn (\w+)/.exec(code)?.[1];
      if (js) script.transformSync(code);
      if (waiting.delete(name)) continue;
      await example(block, { settings: chosen[name], at: 0.04 }, true);
      checked++;
    } catch (error) { fault(page, line, error.message); }
  }
}
for (const name of waiting.keys()) faults.add(`No example named ${name} is waiting`);
for (const said of faults) console.log(said);
console.log(`${pages.size} pages, ${checked} examples checked, ${faults.size} faults`);
process.exit(faults.size ? 1 : 0);
