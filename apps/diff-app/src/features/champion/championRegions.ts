import type { RuneterraRegion } from "./regionRenderers";

export interface RegionPalette {
  region: RuneterraRegion;
  accent: string;
  tone: string;
}

export const REGION_PALETTES: Record<RuneterraRegion, RegionPalette> = {
  Ionia: {
    region: "Ionia",
    accent: "#b99aff",
    tone: "09090b 151321 262044 3a3062 514384 6b56b8 8168d6 9c82e8 b59bf7 cdb8ff e9cbff f1e5ff f8f4ff",
  },
  Zaun: {
    region: "Zaun",
    accent: "#67dbc4",
    tone: "09090b 0f1221 102235 0d3843 124855 215966 327980 419c98 5fc8b2 94d4be c2f4d8 e2f9de fff9ee",
  },
  Piltover: {
    region: "Piltover",
    accent: "#efc27e",
    tone: "09090b 111925 172737 233e54 355a6d 4b7884 6c948f a8a484 c9af79 ecc782 ffda93 ffebb2 fff9e4",
  },
  Shurima: {
    region: "Shurima",
    accent: "#fb8094",
    tone: "09090b 201319 371c29 582533 793040 a4364a c64a58 e76464 fb876f ffaa85 ffcba4 ffe4c0 fff3dd",
  },
  Freljord: {
    region: "Freljord",
    accent: "#77e2ff",
    tone: "09090b 0b121f 0e1c33 102548 122e5c 153870 174184 2f69a3 4792c2 5fbae0 77e2ff bbedf5 fff7ea",
  },
  Noxus: {
    region: "Noxus",
    accent: "#ff7765",
    tone: "09090b 1e0b0f 320d13 470f17 5c101a 70121e 851422 a42d33 c24644 e15e54 ff7765 ffb7a8 fff7ea",
  },
  Demacia: {
    region: "Demacia",
    accent: "#ffdb83",
    tone: "09090b 101826 172641 1e355d 244378 2b5293 3260ae 657fa3 999e99 ccbc8e ffdb83 ffe9b7 fff7ea",
  },
  Bilgewater: {
    region: "Bilgewater",
    accent: "#ffae60",
    tone: "09090b 201110 361915 4d211a 64291e 7a3123 913928 ad5636 c87444 e49152 ffae60 ffd3a5 fff7ea",
  },
  Targon: {
    region: "Targon",
    accent: "#d4b8ff",
    tone: "09090b 15162b 22224c 2e2f6c 3a3c8c 4748ad 5355cd 736eda 9487e6 b49ff3 d4b8ff ead8f5 fff7ea",
  },
  "Shadow Isles": {
    region: "Shadow Isles",
    accent: "#57e9bd",
    tone: "09090b 0b1918 0d2825 0f3832 11473e 13574b 156658 268771 36a88b 47c8a4 57e9bd abf0d4 fff7ea",
  },
  Ixtal: {
    region: "Ixtal",
    accent: "#acf085",
    tone: "09090b 0a1b15 0a2d1f 0b4029 0b5232 0c643c 0c7646 349556 5cb366 84d275 acf085 d6f4b8 fff7ea",
  },
  "The Void": {
    region: "The Void",
    accent: "#f18eff",
    tone: "09090b 1b0d24 2e113d 401556 52186f 651c88 7720a1 963cb9 b457d0 d373e8 f18eff f8c3f5 fff7ea",
  },
  "Bandle City": {
    region: "Bandle City",
    accent: "#ffce6a",
    tone: "09090b 161c14 232f1e 304227 3d5530 4a683a 577b43 81904d aba557 d5b960 ffce6a ffe3aa fff7ea",
  },
};

const CHAMPION_REGION_MAP: Record<string, RuneterraRegion> = {
  // Ionia
  Ahri: "Ionia",
  Akali: "Ionia",
  Hwei: "Ionia",
  Irelia: "Ionia",
  Ivern: "Ionia",
  Jhin: "Ionia",
  Karma: "Ionia",
  Kayn: "Ionia",
  Kennen: "Ionia",
  LeeSin: "Ionia",
  Lillia: "Ionia",
  MasterYi: "Ionia",
  MonkeyKing: "Ionia",
  Rakan: "Ionia",
  Sett: "Ionia",
  Shen: "Ionia",
  Syndra: "Ionia",
  Varus: "Ionia",
  Xayah: "Ionia",
  Yasuo: "Ionia",
  Yone: "Ionia",
  Zed: "Ionia",
  // Zaun
  Blitzcrank: "Zaun",
  DrMundo: "Zaun",
  Ekko: "Zaun",
  Janna: "Zaun",
  Jinx: "Zaun",
  Renata: "Zaun",
  Singed: "Zaun",
  Twitch: "Zaun",
  Urgot: "Zaun",
  Viktor: "Zaun",
  Warwick: "Zaun",
  Zac: "Zaun",
  Zeri: "Zaun",
  Ziggs: "Zaun",
  // Piltover
  Caitlyn: "Piltover",
  Camille: "Piltover",
  Corki: "Piltover",
  Ezreal: "Piltover",
  Heimerdinger: "Piltover",
  Jayce: "Piltover",
  Orianna: "Piltover",
  Seraphine: "Piltover",
  Vi: "Piltover",
  // Shurima
  Aatrox: "Shurima",
  Akshan: "Shurima",
  Amumu: "Shurima",
  Azir: "Shurima",
  KSante: "Shurima",
  Naafiri: "Shurima",
  Nasus: "Shurima",
  Rammus: "Shurima",
  Renekton: "Shurima",
  Sivir: "Shurima",
  Skarner: "Shurima",
  Taliyah: "Shurima",
  Xerath: "Shurima",
  // Freljord
  Anivia: "Freljord",
  Ashe: "Freljord",
  Aurora: "Freljord",
  Braum: "Freljord",
  Gnar: "Freljord",
  Gragas: "Freljord",
  Lissandra: "Freljord",
  Nunu: "Freljord",
  Olaf: "Freljord",
  Ornn: "Freljord",
  Sejuani: "Freljord",
  Trundle: "Freljord",
  Tryndamere: "Freljord",
  Udyr: "Freljord",
  Volibear: "Freljord",
  // Noxus
  Ambessa: "Noxus",
  Annie: "Noxus",
  Briar: "Noxus",
  Cassiopeia: "Noxus",
  Darius: "Noxus",
  Draven: "Noxus",
  Katarina: "Noxus",
  Kled: "Noxus",
  Leblanc: "Noxus",
  Mel: "Noxus",
  Mordekaiser: "Noxus",
  Rell: "Noxus",
  Riven: "Noxus",
  Samira: "Noxus",
  Sion: "Noxus",
  Swain: "Noxus",
  Talon: "Noxus",
  Vladimir: "Noxus",
  // Demacia
  Fiora: "Demacia",
  Galio: "Demacia",
  Garen: "Demacia",
  JarvanIV: "Demacia",
  Kayle: "Demacia",
  Lucian: "Demacia",
  Lux: "Demacia",
  Morgana: "Demacia",
  Poppy: "Demacia",
  Quinn: "Demacia",
  Shyvana: "Demacia",
  Sona: "Demacia",
  Sylas: "Demacia",
  Vayne: "Demacia",
  XinZhao: "Demacia",
  // Bilgewater
  Fizz: "Bilgewater",
  Gangplank: "Bilgewater",
  Graves: "Bilgewater",
  Illaoi: "Bilgewater",
  MissFortune: "Bilgewater",
  Nautilus: "Bilgewater",
  Nilah: "Bilgewater",
  Pyke: "Bilgewater",
  TahmKench: "Bilgewater",
  TwistedFate: "Bilgewater",
  // Targon
  Aphelios: "Targon",
  AurelionSol: "Targon",
  Bard: "Targon",
  Diana: "Targon",
  Leona: "Targon",
  Nami: "Targon",
  Pantheon: "Targon",
  Soraka: "Targon",
  Taric: "Targon",
  Zoe: "Targon",
  // Shadow Isles
  Elise: "Shadow Isles",
  Evelynn: "Shadow Isles",
  Fiddlesticks: "Shadow Isles",
  Gwen: "Shadow Isles",
  Hecarim: "Shadow Isles",
  Kalista: "Shadow Isles",
  Karthus: "Shadow Isles",
  Kindred: "Shadow Isles",
  Maokai: "Shadow Isles",
  Nocturne: "Shadow Isles",
  Senna: "Shadow Isles",
  Shaco: "Shadow Isles",
  Thresh: "Shadow Isles",
  Vex: "Shadow Isles",
  Viego: "Shadow Isles",
  Yorick: "Shadow Isles",
  // Ixtal
  Malphite: "Ixtal",
  Milio: "Ixtal",
  Neeko: "Ixtal",
  Nidalee: "Ixtal",
  Qiyana: "Ixtal",
  Rengar: "Ixtal",
  Zyra: "Ixtal",
  // The Void
  Belveth: "The Void",
  Chogath: "The Void",
  Kaisa: "The Void",
  Kassadin: "The Void",
  Khazix: "The Void",
  KogMaw: "The Void",
  Malzahar: "The Void",
  RekSai: "The Void",
  Velkoz: "The Void",
  // Bandle City
  Lulu: "Bandle City",
  Rumble: "Bandle City",
  Smolder: "Bandle City",
  Teemo: "Bandle City",
  Tristana: "Bandle City",
  Veigar: "Bandle City",
  Yuumi: "Bandle City",
};

const CHAMPION_CROSS_MAP: Record<string, [number, number]> = {
  Ahri: [0.594, 0.238],
  Jinx: [0.643, 0.219],
  Caitlyn: [0.737, 0.21],
  Aatrox: [0.67, 0.31],
  Ashe: [0.662, 0.251],
  Darius: [0.539, 0.152],
  Lux: [0.601, 0.27],
  MissFortune: [0.727, 0.335],
  Diana: [0.681, 0.346],
  Yorick: [0.642, 0.176],
  Qiyana: [0.516, 0.249],
  Velkoz: [0.577, 0.431],
  Teemo: [0.522, 0.289],
};

export function getChampionRegionProfile(
  championKey: string | undefined,
  tags?: string[],
): RegionPalette & { cross: [number, number] } {
  let region: RuneterraRegion =
    (championKey ? CHAMPION_REGION_MAP[championKey] : undefined) ?? "Ionia";

  if (!championKey || !CHAMPION_REGION_MAP[championKey]) {
    const firstTag = tags?.[0]?.toLowerCase() ?? "";
    if (firstTag === "tank") region = "Freljord";
    else if (firstTag === "fighter") region = "Noxus";
    else if (firstTag === "marksman") region = "Piltover";
    else if (firstTag === "assassin") region = "Shadow Isles";
    else if (firstTag === "support") region = "Targon";
    else region = "Ionia";
  }

  const palette = REGION_PALETTES[region];
  const cross: [number, number] =
    (championKey ? CHAMPION_CROSS_MAP[championKey] : undefined) ?? [0.64, 0.25];
  return { ...palette, cross };
}

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const clamp = (x: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, x));
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

function parseShades(tone: string): [number, number, number][] {
  return tone.split(" ").map((rgb) => {
    const m = rgb.match(/../g)!;
    return [parseInt(m[0], 16), parseInt(m[1], 16), parseInt(m[2], 16)];
  });
}

/** Renders the 2px-cell Bayer-dithered champion splash art into the hero canvas. */
export function drawHeroSplash(
  canvas: HTMLCanvasElement,
  source: HTMLImageElement,
  tone: string,
  cross: [number, number],
  championKey?: string,
): boolean {
  if (!source.naturalWidth || !canvas.clientWidth || !canvas.clientHeight) {
    return false;
  }
  const w = Math.ceil(canvas.clientWidth / 2);
  const h = Math.ceil(canvas.clientHeight / 2);
  const pal = parseShades(tone);
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return false;

  const iw = Math.max(w * 1.14, h * (championKey === "Aatrox" ? 4.1 : 3.72));
  const ih = (iw * source.height) / source.width;
  const fx = w * (w < 180 ? 0.73 : 0.665);
  const fy = h * 0.405;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(source, fx - iw * cross[0], fy - ih * cross[1], iw, ih);

  try {
    const imgData = ctx.getImageData(0, 0, w, h);
    const v = imgData.data;
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = 4 * (y * w + x);
        const d = (BAYER[(y % 4) * 4 + (x % 4)] + 0.5) / 16;
        let l = (v[i] * 0.32 + v[i + 1] * 0.5 + v[i + 2] * 0.18) / 255;
        l = clamp((l - 0.045) * 1.13);
        const edge =
          clamp((x / w - 0.02) / 0.5) *
          clamp((1 - y / h) * 5) *
          clamp((1 - x / w) * 9);
        const toneVal = clamp(Math.pow(l, 0.82) * edge);
        const z = clamp(
          Math.floor(toneVal * 11.4 + (d - 0.5) * (2.2 + 1.6 * (1 - toneVal)) + 0.4),
          0,
          12,
        );
        const c = pal[z];
        for (let k = 0; k < 3; k++) {
          const channel = Math.round((v[i + k] * 1.09 + (d - 0.5) * 23) / 17) * 17;
          v[i + k] = mix(c[k], channel, 0.53 * edge);
        }
        v[i + 3] = 255;
      }
    }
    ctx.putImageData(imgData, 0, 0);
    return true;
  } catch {
    return false;
  }
}
