import { all, type Picture, type Pixels, type Percent } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { ring } from "./ring.ts";
import { surface } from "./surface.ts";

type Row = {
  /** The picture to smooth. */
  image: Picture | null;
  /** How far each pixel spreads, in pixels. */
  radius: Pixels<0> | null;
  /** How different two pixels may be and still mix, from 0 to 1. */
  tolerance: Percent<0.02, 1> | null;
};

type Result = {
  /** The smoothed picture. */
  image: Picture | null;
};

export default class SurfaceBlur {
  static meta = {
    name: "Surface Blur",
    description: "Smooth the areas of a picture and keep its edges sharp",
    tags: ["bilateral", "edge preserving", "smart blur", "skin smoothing", "denoise", "noise reduction", "smooth", "cartoon", "soften skin", "beauty"],
    accent: "#8ec5ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M9 2V16" stroke-width="2"/><path d="M5.8 5.5V12.5M12.2 5.5V12.5" stroke-opacity=".5"/><path d="M2.8 7.5V10.5M15.2 7.5V10.5" stroke-opacity=".28"/>
    </svg>`,
  };
  radius: Pixels<0> = 20;
  tolerance: Percent<0.02, 1> = 0.1;

  execute(given: readonly Row[]): Result[] {
    return given.map(row => {
      if (!filled(row)) return { image: null };
      const { image, radius, tolerance } = row;
      return { image: surface(image, radius, tolerance) };
    });
  }

  display({ radius }: Row) {
    const { outputs, index } = all<SurfaceBlur>(), { image } = outputs[index] ?? {};
    return plate(ring(image, radius), field("radius", { step: 1 }), field("tolerance"));
  }
}
