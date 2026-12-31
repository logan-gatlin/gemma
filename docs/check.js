import { prepare } from "../website/make/build.js";
import { docs } from "../website/make/docs.js";
import { drawing } from "../website/make/faces.js";
import { checkExample } from "../website/make/examples.js";
import { source } from "../website/make/kinds.js";
import { contents, pages as gathered } from "./pages.js";

const pages = gathered(source()), index = pages.get("index"), faults = new Set(await prepare());
if (faults.size) throw new Error([...faults].join("\n"));
if (!await drawing()) throw new Error("There is no graphics driver here, so no picture can be checked");
for (const said of await docs(new Map())) faults.add(said);
const listed = contents(index).flatMap(({ pages }) => pages.map(({ slug }) => slug));
const fault = (page, line, said) => faults.add(`docs/${page.slug}.md, line ${line}: ${said}`);
for (const slug of listed) if (!pages.has(slug)) fault(index, 1, `there is no page ${slug}`);
for (const page of pages.values()) if (page !== index && !listed.includes(page.slug)) fault(index, 1, `leaves out ${page.slug}`);

let checked = 0;
for (const page of pages.values()) {
  if (!page.title || !page.lead) fault(page, 1, "needs a title and a sentence below it");
  for (const { name, said, line, to, told } of page === index ? [] : page.parts.flatMap(({ rows }) => rows)) {
    if (!name && !to) fault(page, line, `${said} is no name in code: write it as text`);
    if (!told && !to) fault(page, line, `${said} has no sentence`);
  }
  for (const block of page.fences) {
    try {
      if (await checkExample(block, page.slug)) checked++;
    } catch (error) { fault(page, block.line, error.message); }
  }
}
for (const said of faults) console.log(said);
console.log(`${pages.size} pages, ${checked} examples checked, ${faults.size} faults`);
process.exit(faults.size ? 1 : 0);
