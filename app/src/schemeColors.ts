/** Concrete colors of the 16 built-in schemes, for swatches. Keyed by `builtin:<color>` without the prefix. */
export const SWATCH: Record<string, string> = {
  white: "#cfd5d6",
  orange: "#e06101",
  magenta: "#a9309f",
  light_blue: "#2489c7",
  yellow: "#f1af15",
  lime: "#5ea918",
  pink: "#d5658e",
  gray: "#36393d",
  light_gray: "#7d7d73",
  cyan: "#157788",
  purple: "#64209c",
  blue: "#2c2e8f",
  brown: "#603c20",
  green: "#495b24",
  red: "#8e2121",
  black: "#080a0f",
};

export const swatchOf = (key: string) => SWATCH[key.replace(/^builtin:/, "")];
