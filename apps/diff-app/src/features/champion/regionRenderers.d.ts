export type RuneterraRegion =
  | "Freljord"
  | "Noxus"
  | "Demacia"
  | "Bilgewater"
  | "Targon"
  | "Shadow Isles"
  | "Ixtal"
  | "The Void"
  | "Bandle City"
  | "Ionia"
  | "Zaun"
  | "Piltover"
  | "Shurima";

export function drawRegionLandscape(
  canvas: HTMLCanvasElement,
  region: RuneterraRegion,
  east: boolean,
  cover?: boolean,
): void;
