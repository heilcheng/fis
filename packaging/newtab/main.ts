// fis's new-tab scene: the ascii-sharks ocean on its dark stage, slowed down.
import { OceanEngine } from "../../vendor/ascii-sharks/src";

declare const FIS: { still: boolean };

const canvas = document.querySelector("canvas")!;
new OceanEngine(
  canvas,
  [
    { kind: "whale", size: 1.0 },
    { kind: "greathammer", size: 0.85 },
    { kind: "thresher", size: 0.8 },
    { kind: "hammerhead", size: 0.72 },
    { kind: "tiger", size: 0.7 },
  ],
  { theme: "dark", contain: true, still: FIS.still, speed: 0.4, fps: 10, maxDpr: 1 },
);
