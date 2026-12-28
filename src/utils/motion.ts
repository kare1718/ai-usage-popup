import { useSyncExternalStore } from "react";
import type { AppSettings } from "../types";

const systemMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
function subscribe(update: () => void) {
  systemMotion.addEventListener("change", update);
  return () => systemMotion.removeEventListener("change", update);
}
const reduced = () => systemMotion.matches;

// An explicit choice is limited to the pixel-art scene. Other UI motion still
// follows the operating system and no Windows setting is changed.
export function useCharacterMotion(
  mode: AppSettings["characterMotion"] | undefined,
) {
  const reduce = useSyncExternalStore(subscribe, reduced);
  return mode === "on" || (mode !== "off" && !reduce) ? "on" : "off";
}
