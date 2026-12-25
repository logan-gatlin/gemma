import { mineral } from "./mineral.js";
for (const box of document.querySelectorAll("[data-install]")) {
  const button = box.querySelector("button"), code = box.querySelector("code"), said = box.querySelector("[data-said]");
  button.addEventListener("click", async () => {
    let done = true;
    try { await navigator.clipboard.writeText(code.textContent); } catch {
      const range = document.createRange(); range.selectNodeContents(code);
      const chosen = getSelection(); chosen.removeAllRanges(); chosen.addRange(range);
      done = false;
    }
    said.textContent = done ? "Copied. Paste it in a terminal and press Enter." : "The line is selected. Copy it, and paste it in a terminal.";
  });
}
const read = async (path, otherwise) => { try { const answer = await fetch(path); return answer.ok ? await answer.json() : otherwise; } catch { return otherwise; } };
const [{ version, name }, names] = await Promise.all([read("/latest.json", { version: "0.0.1", name: "Barium" }), read("minerals.json", [])]);
for (const at of document.querySelectorAll("[data-mineral]")) mineral(name, at);
for (const at of document.querySelectorAll("[data-version]")) at.textContent = version;
for (const at of document.querySelectorAll("[data-name]")) at.textContent = name;
const now = names.indexOf(name), row = document.getElementById("row");
row.innerHTML = names.slice(Math.max(1, now - 5), now + 1).map((name, i, all) => `<li><span></span><b>${name}</b> 0.0.${now - all.length + 1 + i}</li>`).join("") + (names[now + 1] ? `<li><i>${names[now + 1][0]}</i>The next one begins with ${names[now + 1][0]}.</li>` : "");
row.querySelectorAll("span").forEach(at => mineral(at.nextSibling.textContent, at));
