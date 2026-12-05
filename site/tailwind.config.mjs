import preset from "@bundu/ui/tailwind-preset";

/** The palette, type scale and radii all come from the Mzizi preset. */
export default {
  presets: [preset],
  content: ["./src/**/*.{astro,ts}", "./node_modules/@bundu/ui/src/**/*.{astro,ts}"],
};
