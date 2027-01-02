import { expect, test } from "bun:test";
import { LIMIT, Visitors, Waiting, type Turn } from "../src/visitors.ts";

test("a busy server keeps a visitor’s last delivered value until the tab reloads", () => {
  const visitors = new Visitors(), waiting = new Waiting(), stars = "x".repeat(150000);
  const tab = { id: 1, came: [1, "came", "first"] as Turn, web: true };
  const other = { id: 2, came: [2, "came", "other"] as Turn, web: true };
  const tabs = new Map([["tab", tab], ["other", other]]);
  visitors.advance([tab.came, other.came, [1, "sent", JSON.stringify(stars), 300000]], 1);
  waiting.add([1, "sent", "42"], tabs);
  for (let i = 0; i < LIMIT; i++) waiting.add([2, "sent", String(i)], tabs);
  const kept = visitors.advance(waiting.take(2 * LIMIT), 2);
  expect(visitors.read({}, "", 2).visitors[0].value).toBe(stars);
  expect(kept.released).toBe(0);
  waiting.add([2, "full"], tabs);
  tab.came = [1, "came", "again"];
  waiting.add(tab.came, tabs);
  for (let i = 0; i < 2 * LIMIT; i++) {
    other.came = [2, "came", String(i)];
    waiting.add(other.came, tabs);
  }
  const reset = visitors.advance(waiting.take(2 * LIMIT), 3);
  expect(visitors.read({}, "", 3).visitors[0].value).toBeNull();
  expect(reset.released).toBe(300000);
  expect(visitors.full).toBe(3);
});
