import addresses from "./addresses.ts";
import background from "./background.ts";
import cameras from "./cameras.ts";
import cards from "./cards.ts";
import doors from "./doors.ts";
import envoy from "./envoy.ts";
import ferry from "./ferry.ts";
import film from "./film.ts";
import groups from "./groups.ts";
import helper from "./helper.ts";
import items from "./items.ts";
import kinds from "./kinds.ts";
import late from "./late.ts";
import live from "./live.ts";
import media from "./media.ts";
import pace from "./pace.ts";
import pages from "./pages.ts";
import pictures from "./pictures.ts";
import radio from "./radio.ts";
import rows from "./rows.ts";
import saver from "./saver.ts";
import schemes from "./schemes.ts";
import simulation from "./simulation.ts";
import sound from "./sound.ts";
import steps from "./steps.ts";
import values from "./values.ts";
import type { Makes } from "./types.ts";

export default (budget: number): Makes => ({
  values, kinds, late, media, steps, cards, simulation, groups, background, items, sound, helper,
  addresses, envoy, ferry, radio, schemes, film, live, saver, doors, pace, pages, cameras, rows, pictures: pictures(budget),
});
