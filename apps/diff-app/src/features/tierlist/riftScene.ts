// Procedural Bayer-dithered pixel-art landscapes reactive to local wall-clock time.

export interface Atmosphere {
  colors: [number, number, number][];
  sun: boolean;
  mx: number;
  my: number;
  stars: number;
  hour: number;
  daylight: number;
}

const clamp = (x: number, lo = 0, hi = 1): number => Math.min(hi, Math.max(lo, x));
const mix = (a: number, b: number, t: number): number => a + (b - a) * t;

const SWATCHES = {
  night:
    "09090b 0e1422 16243b 1d3152 27436f 335790 416db0 5789d1 74a3e4 93bef5 b6d4ff d2e7ff ebf6ff",
  blue:
    "09090b 121326 242041 352a57 49346a 61417c 865583 b6698c d68393 f7ac99 ffd29c ffdfb5 fff0db",
  dawn:
    "09090b 16172a 312745 4f3559 71456a 985d78 c97781 f09288 ffb38a ffd494 ffdb9a ffecb2 fff9df",
  morning:
    "09090b 112030 1c3547 2d5366 437888 6d99a3 8bb4bb b1d0cc f5d6a0 ffe6ac fff2be fffad5 fffff0",
  day:
    "09090b 0f1b22 12333c 194956 24677b 3689ad 4eaade 78c4ec a6def8 e2f4ff ffd16b ffe799 fffbdb",
  late:
    "09090b 101e2b 202e44 344964 4b6884 6d88a1 9ba29f cac396 ffd085 ffe2a1 ffcb56 ffe887 fffad2",
  sunset:
    "09090b 211729 3d263e 62334a 8d4251 be5451 e8714d fa9044 fdb856 ffd074 ffd368 ffe18d fff4ca",
} as const;

type SwatchName = keyof typeof SWATCHES;

const RAMPS: Record<SwatchName, [number, number, number][]> = Object.fromEntries(
  (Object.entries(SWATCHES) as [SwatchName, string][]).map(([k, s]) => [
    k,
    s.split(" ").map((rgb) => {
      const m = rgb.match(/../g)!;
      return [parseInt(m[0], 16), parseInt(m[1], 16), parseInt(m[2], 16)] as [
        number,
        number,
        number,
      ];
    }),
  ]),
) as Record<SwatchName, [number, number, number][]>;

const CYCLE: Array<[number, SwatchName, number]> = [
  [0, "night", 1],
  [4.75, "night", 1],
  [5.6, "blue", 0.35],
  [6.5, "dawn", 0.05],
  [8, "morning", 0],
  [10.5, "day", 0],
  [15.8, "day", 0],
  [17.7, "late", 0],
  [19, "sunset", 0],
  [19.65, "sunset", 0.08],
  [20.35, "blue", 0.38],
  [21.5, "night", 1],
  [24, "night", 1],
];

export function atmosphere(rawHour: number): Atmosphere {
  const hour = ((rawHour % 24) + 24) % 24;
  const idx = Math.max(
    1,
    CYCLE.findIndex((s) => s[0] > hour),
  );
  const [a, A, n1] = CYCLE[idx - 1];
  const [b, B, n2] = CYCLE[idx];
  const u = (hour - a) / (b - a);
  const f = u * u * (3 - 2 * u);
  const colors = RAMPS[A].map(
    (c, i) =>
      [
        Math.round(mix(c[0], RAMPS[B][i][0], f)),
        Math.round(mix(c[1], RAMPS[B][i][1], f)),
        Math.round(mix(c[2], RAMPS[B][i][2], f)),
      ] as [number, number, number],
  );
  const sun = hour >= 5.6 && hour < 20.35;
  const p = sun ? (hour - 5.6) / 14.75 : ((hour + 3.65) % 24) / 9.25;
  const elevation = Math.sin(p * Math.PI);
  const mx = Math.round(sun ? 293 + 34 * p : 293 + 49 * p);
  const my = Math.round(
    sun ? 56 - 32 * elevation ** 0.38 : 56 - 30 * elevation ** 0.33,
  );
  return {
    colors,
    sun,
    mx,
    my,
    stars: mix(n1, n2, f),
    hour,
    daylight: sun ? clamp(elevation * 3) : 0,
  };
}

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

function atlas(canvas: HTMLCanvasElement, w: number, h: number, initial = 807) {
  canvas.width = w;
  canvas.height = h;
  let seed = initial;
  const random = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const roll = (n: number) => Math.floor(random() * n);
  const points = new Float32Array(w * h);

  const set = (x: number, y: number, n: number) => {
    const ix = Math.floor(x);
    const iy = Math.floor(y);
    if (ix >= 0 && iy >= 0 && ix < w && iy < h) points[iy * w + ix] = n;
  };

  const rect = (x: number, y: number, a: number, b: number, n: number) => {
    for (let i = x; i < x + a; i++) {
      for (let j = y; j < y + b; j++) set(i, j, n);
    }
  };

  const line = (x: number, y: number, X: number, Y: number, n: number) => {
    const l = Math.max(Math.abs(X - x), Math.abs(Y - y), 1);
    for (let i = 0; i <= l; i++) {
      set(x + 0.5 + ((X - x) * i) / l, y + 0.5 + ((Y - y) * i) / l, n);
    }
  };

  const glow = (x: number, y: number, r: number, power: number) => {
    for (let i = -r; i <= r; i++) {
      for (let j = -r; j <= r; j++) {
        const d = Math.hypot(i, j) / r;
        if (d < 1 && x + i >= 0 && y + j >= 0 && y + j < h && x + i < w) {
          points[(y + j) * w + x + i] += power * (1 - d) ** 2;
        }
      }
    }
  };

  const ridge = (
    coords: Array<[number, number]>,
    base: number,
    haze: number,
    rough: number,
    edge = 0,
  ) => {
    let wobble = 0;
    for (let k = 0; k < coords.length - 1; k++) {
      const [x, y] = coords[k];
      const [X, Y] = coords[k + 1];
      for (let i = x; i < X; i++) {
        wobble = wobble * 0.68 + (random() - 0.5) * rough;
        const height = Math.round(y + ((Y - y) * (i - x)) / (X - x) + wobble);
        for (let j = height; j < h; j++) {
          set(i, j, base + haze * Math.min(1, (j - height) / 18));
        }
        if (edge && (Y > y) === (i < 316)) {
          const len = roll(4) + 1;
          for (let j = 0; j < len; j++) {
            set(i, height + j, base + (1 - j / len) * edge);
          }
        }
      }
    }
  };

  function pine(x: number, base: number, height: number, tone: number) {
    const y = base - height;
    rect(x, y, 1, height, tone);
    for (let k = 2; k < height; k++) {
      const l = Math.floor((k % 4 === 0 ? 0.85 : 1) * k * 0.19 + random() * 0.9);
      line(x, y + k - 1, x - l, y + k + roll(2), tone);
      line(x, y + k - 1, x + l, y + k + roll(2), tone);
    }
  }

  function spire(
    x: number,
    base: number,
    height: number,
    r: number,
    lit = false,
  ) {
    const y = base - height;
    rect(x - r, y + 6, 2 * r + 1, height - 5, 1.53);
    rect(x - r, y + 7, 2, height - 6, 3);
    for (let i = -r; i <= r; i++) line(x + i, y + 8, x, y, 1.34);
    line(x - r, y + 7, x, y, 3.8);
    line(x, y, x, y - 3, 1.8);
    rect(x - r - 1, y + 7, 2 * r + 3, 1, 1.1);
    rect(x - r - 1, y + 9, 2 * r + 3, 1, 1.25);
    for (let k = y + 12; k < base - 1; k += 4) {
      for (let i = x - r + 1; i <= x + r - 1; i += 2) {
        rect(i, k, 1, 2, roll(3) === 0 ? 6.7 : 0.6);
      }
    }
    if (lit) {
      rect(x - 1, y - 6, 3, 3, 8.5);
      rect(x, y - 8, 1, 7, 11);
      glow(x, y - 5, 12, 3.8);
      for (let k = 0; k < y - 8; k++) set(x, k, 5.6);
      line(x - 4, y - 5, x + 4, y - 5, 8.1);
      set(x, y - 5, 12);
    } else if (height >= 17) {
      line(x, y - 3, x + 4, y - 2, 2);
      line(x + 1, y - 2, x + 6, y - 2, 2);
      set(x + 1, y - 1, 2);
    }
  }

  function paint(
    colors: [number, number, number][],
    weight?: (v: number, x: number, y: number) => number,
  ) {
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const out = ctx.createImageData(w, h);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const i = y * w + x;
        const v = weight ? weight(points[i], x, y) : points[i];
        const index = clamp(
          Math.floor(v + (BAYER[(x % 4) + (y % 4) * 4] + 0.5) / 16),
          0,
          12,
        );
        const c = colors[index];
        out.data[4 * i] = c[0];
        out.data[4 * i + 1] = c[1];
        out.data[4 * i + 2] = c[2];
        out.data[4 * i + 3] = 255;
      }
    }
    ctx.putImageData(out, 0, 0);
  }

  return {
    points,
    set,
    rect,
    line,
    glow,
    pine,
    spire,
    ridge,
    random,
    roll,
    paint,
    seed: (n: number) => {
      seed = n;
    },
  };
}

/** Draws the 448×72 masthead panorama. */
export function drawRift(canvas: HTMLCanvasElement, light: Atmosphere): void {
  const { sun, mx, my, stars, colors, daylight } = light;
  const w = 448;
  const h = 72;
  const d = atlas(canvas, w, h);
  const { points, set, rect, line, glow, pine, spire, ridge, random, roll, paint } = d;

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const west = clamp(1 - Math.abs(x - mx) / 255);
      const luminance = 1.5 + west * 1.1 + Math.min(y, 46) * 0.085 + daylight * 1.72;
      set(x, y, luminance);
    }
  }
  glow(mx, my, sun ? 80 : 110, sun ? 1.7 : 3.05);

  for (let i = 0; i < 190; i++) {
    const x = roll(w);
    const y = roll(39);
    const v = 4.6 + random() * 3.5;
    if (stars === 0) continue;
    const l = points[y * w + x];
    const starVal = (amount: number) => mix(l, amount, stars);
    set(x, y, starVal(v));
    if (!(i % 27)) {
      line(x - 1, y, x + 1, y, starVal(7));
      line(x, y - 1, x, y + 1, starVal(7));
      set(x, y, starVal(10));
      glow(x, y, 6, stars);
    }
  }

  if (sun) {
    for (let y = 0; y < 52; y++) {
      for (let x = 204; x < 411; x++) {
        const angle = Math.atan2(y - my, x - mx);
        const r = Math.hypot(y - my, x - mx);
        const rays = Math.pow(Math.abs(Math.cos(angle * 6 + 0.51)), 14);
        points[w * y + x] +=
          rays * clamp(1 - r / 88) * 0.88 + 1.4 * clamp((23 - r) / 10);
      }
    }
  }

  for (let x = -16; x <= 16; x++) {
    for (let y = -16; y <= 16; y++) {
      const radius = Math.hypot(x, y);
      if (radius < (sun ? 14 : 15.6)) {
        set(
          x + mx,
          y + my,
          sun
            ? radius > 12.2
              ? 10.3
              : 12 - clamp((y - 1) / 13)
            : 11.55 - y * 0.046,
        );
      }
    }
  }

  for (let i = 0; i < 45; i++) {
    const x = roll(380) + 50;
    const y = roll(29) + 6;
    const visible = Math.abs(x - mx) > 36;
    for (let j = 0; j < 4; j++) {
      const a = roll(26) + 5;
      const xx = x - a / 2 + roll(20);
      const yy = y + roll(4);
      if (visible) {
        rect(xx, yy, a, 1, Math.min(8.7, points[y * w + Math.min(x, w - 1)] + 0.65));
      }
    }
  }

  if (sun) {
    for (const [x, y, size] of [
      [169, 17, 13],
      [230, 10, 8],
      [255, 21, 10],
      [292, 34, 6],
      [363, 29, 9],
      [391, 11, 11],
    ]) {
      if (Math.abs(x - mx) < size * 2) {
        for (let i = 0; i < 22; i++) random();
        continue;
      }
      for (let j = 0; j < 11; j++) {
        const a = roll(4 * size) - 2 * size;
        const r = 2 + roll(size * 0.8);
        for (let i = -r; i <= r; i++) {
          const alt = Math.floor(Math.sqrt(r * r - i * i));
          rect(x + a + i, y - alt, 1, alt + 1, 8.35);
          set(x + a + i, y - alt, 9);
        }
      }
      rect(x - 2 * size - 5, y + 1, 4 * size + 11, 1, 7.8);
    }
  }

  for (const [x, y, n] of [
    [-31, 1, 25],
    [-21, 2, 18],
    [-11, 4, 12],
    [7, -3, 26],
    [14, -4, 16],
    [-2, 8, 19],
    [-26, 8, 16],
  ]) {
    rect(x + mx, y + my, n, 1, 8.85);
  }

  d.seed(425);
  ridge(
    [
      [0, 40],
      [135, 27],
      [171, 34],
      [202, 20],
      [227, 38],
      [252, 22],
      [265, 32],
      [276, 25],
      [286, 36],
      [295, 29],
      [314, 44],
      [349, 24],
      [355, 32],
      [382, 25],
      [404, 31],
      [448, 21],
    ],
    5.2,
    2.1,
    2,
    1.4,
  );
  ridge(
    [
      [0, 40],
      [134, 32],
      [168, 16],
      [176, 23],
      [185, 18],
      [215, 45],
      [241, 32],
      [273, 47],
      [288, 41],
      [305, 52],
      [342, 33],
      [378, 43],
      [420, 20],
      [448, 36],
    ],
    3.8,
    2.35,
    2.2,
    1.2,
  );
  ridge(
    [
      [0, 29],
      [150, 36],
      [179, 25],
      [196, 40],
      [220, 46],
      [247, 40],
      [281, 52],
      [297, 54],
      [323, 52],
      [360, 42],
      [388, 38],
      [448, 25],
    ],
    2.6,
    2.42,
    1.5,
  );

  for (let i = 0; i < 150; i++) {
    const x = roll(316) + 135;
    const y = 54 - Math.floor(Math.abs(310 - x) * 0.105);
    pine(x, y, 2 + roll(6), 3.12);
  }
  for (let x = 207; x < 405; x++) {
    for (let y = 54; y < h; y++) {
      set(
        x,
        y,
        3.5 +
          (3 + daylight * 1.6) * Math.exp(-Math.abs((mx + 311) / 2 - x) / 19) -
          0.09 * (y - 54),
      );
    }
  }
  for (let i = 0; i < 130; i++) {
    const x = roll(122) + 252;
    rect(
      x,
      54 + roll(17),
      1 + roll(7),
      1,
      Math.abs(x - (mx + 311) / 2) < 10 ? 6 + random() * 4 : 3 + random() * 2,
    );
  }

  d.seed(855);
  spire(349, 49, 17, 2);
  spire(374, 40, 23, 3);
  spire(357, 44, 21, 2);
  rect(352, 32, 27, 13, 1.6);
  rect(351, 34, 29, 1, 1);
  for (let x = 352; x < 380; x += 3) rect(x, 31, 2, 2, 1.6);
  spire(365, 42, 27, 4, true);
  spire(379, 41, 17, 2);
  rect(323, 46, 41, 2, 1.6);
  for (let i = 0; i < 4; i++) {
    const x = 323 + 10 * i;
    for (let j = 0; j < 10; j++) {
      rect(x + j, 48, 1, 6 - Math.sqrt(24 - (j - 4.5) ** 2), 1.6);
    }
    rect(x - 1, 48, 2, 10, 1.6);
    rect(x - 1, 44, 2, 2, 1.6);
  }

  ridge(
    [
      [0, 38],
      [173, 42],
      [221, 55],
      [252, 50],
      [285, 58],
      [292, 61],
      [300, 74],
      [319, 74],
      [330, 54],
      [343, 51],
      [351, 40],
      [369, 39],
      [382, 35],
      [398, 43],
      [411, 36],
      [448, 27],
    ],
    1.45,
    0.85,
    1.2,
    0.9,
  );
  for (let x = 221; x < 259; x += 4) pine(x, 54, 4 + roll(10), 1.7);
  for (let x = 382; x < 440; x += 3) pine(x, 41, 4 + roll(12), 1.5);
  for (let i = 0; i < 17; i++) rect(352 + roll(28), 35 + roll(8), 1, 1, 7);
  for (let i = 0; i < 4; i++) {
    const x = 250 + roll(26);
    const y = 11 + roll(11);
    line(x, y, x + 2, y + 1, 1.7);
    line(x + 2, y + 1, x + 4, y - 1, 1.7);
  }

  ridge(
    [
      [0, 25],
      [155, 32],
      [184, 46],
      [201, 42],
      [231, 57],
      [253, 57],
      [269, 63],
      [283, 64],
      [304, 75],
      [328, 70],
      [351, 55],
      [382, 52],
      [407, 39],
      [427, 45],
      [448, 33],
    ],
    0.43,
    0.2,
    2,
  );
  for (let i = 0; i < 105; i++) {
    let x = roll(160) + 117;
    pine(x, 67, roll(20) + 3 + (278 - x) * 0.18, 0.4);
    x = roll(98) + 352;
    pine(x, 61, roll(19) + 2 + (x - 352) * 0.36, 0.3);
  }
  for (const [x, y, a] of [
    [251, 56, 27],
    [240, 60, 37],
    [215, 62, 43],
    [401, 53, 31],
    [408, 49, 39],
    [417, 52, 30],
    [371, 64, 15],
    [383, 57, 20],
  ]) {
    pine(x, y + 5, a, 0.3);
  }

  paint(colors, (v, x) => v * clamp(Math.min((x - 65) / 183, (462 - x) / 43)));
}

/** Draws a 168×540 widescreen side valley (west: citadel + cascades, east: stone viaduct + crystal shrine). */
export function drawValley(
  canvas: HTMLCanvasElement,
  light: Atmosphere,
  east: boolean,
): void {
  const { stars, colors, daylight } = light;
  const w = 168;
  const h = 540;
  const d = atlas(canvas, w, h, east ? 734 : 5255);
  const { points, set, rect, line, glow, pine, spire, ridge, random, roll, paint } = d;

  const field = (x: number, y: number) =>
    points[clamp(Math.round(y), 0, h - 1) * w + clamp(Math.round(x), 0, w - 1)];
  const add = (x: number, y: number, v: number) => set(x, y, field(x, y) + v);

  function polyline(path: Array<[number, number]>, color: number) {
    for (let i = 1; i < path.length; i++) {
      line(path[i - 1][0], path[i - 1][1], path[i][0], path[i][1], color);
    }
  }

  function star(x: number, y: number, r: number, b: number) {
    glow(x, y, 5 * r, 1.7);
    line(x - r, y, x + r, y, b * 0.78);
    line(x, y - r - 1, x, y + r + 1, b * 0.82);
    set(x, y, b);
  }

  function pennant(x: number, y: number, s: number, dir: number) {
    line(x, y, x, y + s * 2, 1.25);
    for (let j = 0; j < s * 1.6; j++) {
      const alt = y + 1 + Math.round(0.13 * s * Math.sin(j / 3));
      rect(x + dir * j, alt, 1, Math.ceil(s * 0.51 - j / 3), 1.2);
      if (j < s * 0.7) set(x + dir * j, alt + 1, 2.4);
    }
  }

  function fort(x: number, base: number, half: number, height: number) {
    const y = base - height;
    rect(x - half, y, 2 * half + 1, height, 1.3);
    rect(x + 1, y, half, height, 2.25);
    for (let k = 0; k < height; k += 8) rect(x - half - 1, y + k, 2 * half + 3, 1, 0.95);
    for (let k = -half; k <= half; k += 4) rect(x + k, y - 2, 2, 2, 1.35);
    for (let k = -half + 2; k < half; k += 4) {
      for (let j = 4; j < height - 1; j += 8) {
        const lit = roll(4) === 1;
        rect(x + k, y + j, 1, 3, lit ? 7.2 : 0.68);
        if (lit) glow(x + k, y + j, 4, 1);
      }
    }
  }

  function falls(
    x: number,
    y: number,
    width: number,
    length: number,
    lightness: number,
  ) {
    const end = y + length;
    for (let j = 0; j < width; j++) {
      const a = lightness + random() * 0.86 - 0.43;
      const gap = roll(9) === 0;
      const offset = roll(4);
      for (let k = 0; k < length; k++) {
        if (gap && k > 16) continue;
        const rise = k / length;
        const drift = Math.floor(
          (j / width - 0.5) * Math.max(0, 4 - Math.abs(4 - k / 2)),
        );
        set(
          x + j + drift,
          y + k + offset,
          a + 0.55 * Math.cos(rise * 6) + random() * 0.33 + rise * 0.6,
        );
      }
    }
    for (let i = 0; i < width * 3; i++) {
      const xx = x + roll(width);
      const yy = y + roll(length - 8);
      rect(xx, yy, 1, 1 + roll(7), lightness + 1.03);
    }
    rect(x - 1, y, width + 2, 1, lightness + 1.4);
    glow(x + (width >> 1), end, 23, 1.15);
    for (let i = 0; i < width * 3; i++) {
      const xx = x + roll(width + 14) - 7;
      const yy = end - roll(7);
      rect(xx, yy, 1 + roll(3), 1, lightness + random() * 0.72);
    }
  }

  function clouds(x: number, y: number, l: number, n: number) {
    for (let j = 0; j < l; j++) {
      const t = j / l;
      const base = Math.sin(t * Math.PI);
      const hh = Math.floor(
        (5 + Math.cos(t * 20) * 1.8 + Math.sin(t * 35) * 1.2 + random()) * base,
      );
      for (let k = 0; k < hh; k++) add(x + j, y - k, n * base * (0.53 + k / hh));
    }
    for (let i = 0; i < 20; i++) {
      const xx = x - 8 + roll(l);
      const yy = y + roll(4);
      for (let j = 0; j < roll(20); j++) add(xx + j, yy, n * 0.42);
    }
  }

  function cliffs(
    path: Array<[number, number]>,
    base: number,
    depth: number,
    dir = 1,
  ) {
    const heights: number[] = [];
    for (let k = 1; k < path.length; k++) {
      const [x, y] = path[k - 1];
      const [X, Y] = path[k];
      let offset = 0;
      for (let i = x; i < X; i++) {
        if (roll(4) === 0) offset = roll(6) - 3;
        const top = Math.round(mix(y, Y, (i - x) / (X - x))) + offset + roll(2);
        heights[i] = top;
        const crag =
          random() * 0.48 + Math.sin(i * 0.68) * 0.22 + Math.cos(i * 0.28) * 0.18;
        const len = roll(80) + 10;
        for (let j = top; j < h; j++) {
          const amt = clamp(1 - (j - top) / len) * crag;
          const v = base + depth * clamp((j - top) / 100) + amt;
          set(i, j, v);
        }
        if ((Y > y) === (dir > 0)) rect(i, top, 1, 1 + roll(4), base + 1.1);
        if (roll(4) === 0) pine(i, top + 2, roll(13) + 4, base + 0.14);
      }
    }
    return heights;
  }

  function woods(
    path: Array<[number, number]>,
    base: number,
    n: number,
    width: number,
    factor = 1,
  ) {
    const surface = cliffs(path, base, 0.25);
    for (let i = 0; i < n; i++) {
      const x = roll(w);
      if (surface[x] == null) continue;
      const height = (roll(width) + 6) * factor;
      pine(x, surface[x] + 3, height, base + random() * 0.24);
    }
  }

  function arch(x: number, y: number, r: number, tone: number) {
    for (let j = -r; j <= r; j++) {
      const rise = r - Math.sqrt(Math.max(0, r * r - j * j));
      rect(x + j, y, 1, rise + 4, tone);
      set(x + j, y + Math.round(rise) + 3, tone + 0.88);
    }
    for (const a of [-1, 1]) {
      const p = x + a * r;
      rect(p - 2, y, 5, 120, tone);
      rect(p - 3, y + r + 2, 7, 3, tone + 0.25);
      rect(p - 2, y, 1, 80, tone + 0.91);
    }
  }

  const horizon = east ? 205 : 184;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const height = clamp(y / horizon);
      set(
        x,
        y,
        1.05 + daylight * 0.85 + 4.78 * height + 0.5 * Math.cos(y * 0.022 + x * 0.011),
      );
    }
  }
  glow(east ? 74 : 77, horizon - 22, 100, 2.12);

  for (let i = 0; i < 230; i++) {
    const x = roll(w);
    const y = roll(182);
    if (i % 39 === 0) {
      if (stars > 0) star(x, y, 1, field(x, y) + stars * 5);
    } else {
      add(x, y, random() * stars * 5);
    }
  }

  for (let i = 0; i < 16; i++) {
    const x = roll(202) - 48;
    const y = roll(147) + 26;
    clouds(x, y, roll(64) + 27, 0.17 + daylight * 0.68);
  }

  ridge(
    east
      ? [
          [0, 147],
          [16, 112],
          [21, 124],
          [29, 120],
          [58, 177],
          [74, 169],
          [91, 191],
          [114, 148],
          [132, 178],
          [153, 131],
          [168, 144],
        ]
      : [
          [0, 111],
          [47, 166],
          [69, 145],
          [101, 185],
          [128, 126],
          [137, 137],
          [151, 118],
          [168, 142],
        ],
    3.82,
    1.38,
    3.8,
    1.4,
  );
  ridge(
    east
      ? [
          [0, 178],
          [21, 155],
          [32, 183],
          [49, 161],
          [58, 175],
          [67, 164],
          [98, 221],
          [114, 163],
          [129, 136],
          [147, 146],
          [168, 108],
        ]
      : [
          [0, 138],
          [26, 179],
          [60, 152],
          [68, 172],
          [85, 153],
          [92, 183],
          [110, 200],
          [143, 168],
          [168, 158],
        ],
    3.1,
    1.5,
    3.1,
    0.9,
  );

  for (let i = 0; i < 7; i++) {
    const x = (east ? 53 : 81) + roll(39);
    const y = 91 + roll(28);
    const l = roll(3) + 1;
    line(x - l, y, x, y + 1, 1.35);
    line(x, y + 1, x + l + 1, y - 1, 1.35);
  }

  cliffs(
    east
      ? [
          [0, 152],
          [28, 183],
          [34, 203],
          [49, 207],
          [55, 244],
          [80, 257],
          [97, 212],
          [137, 182],
          [168, 175],
        ]
      : [
          [0, 146],
          [37, 181],
          [51, 179],
          [90, 218],
          [105, 220],
          [114, 199],
          [139, 198],
          [143, 160],
          [168, 146],
        ],
    2.72,
    1.75,
  );

  if (!east) {
    // West: citadel high on a shelf, then cascades and river.
    falls(115, 204, 5, 80, 4.76);
    falls(125, 204, 2, 63, 4.8);
    spire(64, 217, 46, 5);
    spire(17, 184, 63, 4);
    fort(43, 223, 21, 54);
    fort(60, 221, 16, 24);
    spire(55, 195, 61, 4);
    fort(39, 183, 10, 40);
    const beacon = Array.from({ length: 94 }, (_, y) => field(39, y));
    spire(39, 157, 58, 6, true);
    beacon.forEach((v, y) => set(39, y, mix(v, field(39, y), clamp((y - 39) / 50))));
    spire(26, 182, 53, 4);
    spire(49, 184, 38, 3);
    pennant(25, 118, 9, 1);
    spire(72, 200, 30, 3);
    fort(31, 225, 8, 34);
    fort(7, 200, 10, 58);
    for (let i = 0; i < 4; i++) {
      const x = 8 + i * 12;
      spire(x, 204, 28 + roll(20), 3);
    }
    cliffs(
      [
        [0, 184],
        [16, 190],
        [50, 208],
        [58, 225],
        [82, 229],
        [89, 280],
        [111, 295],
        [134, 261],
        [148, 258],
        [160, 237],
        [168, 234],
      ],
      1.54,
      1.92,
    );
    falls(52, 228, 3, 73, 4.62);
    falls(60, 228, 12, 93, 5.7);
    falls(75, 230, 4, 91, 5);
    cliffs(
      [
        [0, 227],
        [17, 241],
        [25, 280],
        [38, 291],
        [53, 314],
        [76, 319],
        [92, 308],
        [110, 312],
        [124, 293],
        [148, 282],
        [168, 280],
      ],
      1.73,
      2,
    );
    for (let i = 0; i < 130; i++) {
      const x = 30 + roll(93);
      const y = 317 + roll(15);
      rect(x, y, roll(9) + 1, 1, 3.8 + random() * 1.32);
    }
    glow(69, 320, 36, 1.95);
    falls(81, 330, 6, 96, 4.45);
    falls(92, 328, 14, 114, 4.68);
    falls(112, 329, 3, 110, 4.45);
    woods(
      [
        [0, 292],
        [18, 326],
        [46, 334],
        [60, 345],
        [71, 388],
        [93, 429],
        [111, 422],
        [122, 392],
        [134, 348],
        [147, 338],
        [168, 298],
      ],
      1.14,
      100,
      34,
    );
  } else {
    // East: narrow stone viaduct below a ruined sky shrine with glowing crystal.
    spire(83, 258, 37, 3);
    spire(67, 261, 53, 3);
    fort(77, 261, 13, 16);
    cliffs(
      [
        [0, 218],
        [46, 237],
        [64, 251],
        [87, 246],
        [98, 202],
        [115, 201],
        [132, 178],
        [143, 168],
        [168, 171],
      ],
      2.25,
      2.1,
      -1,
    );
    falls(52, 249, 7, 102, 4.62);
    falls(61, 251, 3, 105, 4.34);
    for (let i = 0; i < 3; i++) arch(19 + i * 40, 269, 20, 1.23);
    rect(0, 265, 131, 5, 1.04);
    rect(0, 265, 131, 1, 3.47);
    for (let i = 0; i < 12; i++) {
      const x = i * 10 + 8;
      rect(x, 261, 2, 5, 1.27);
      if (i % 3 === 0) {
        rect(x, 259, 2, 2, 8.35);
        glow(x, 260, 6, 1.6);
      }
    }
    fort(120, 248, 14, 66);
    fort(111, 200, 5, 40);
    fort(129, 210, 5, 54);
    for (const s of [-1, 1]) {
      const x = 120 + 10 * s;
      for (let j = 0; j < 20; j++) {
        const span = Math.max(1, Math.floor(j * 0.23));
        const base = x + Math.round(s * (20 - j) * 0.16);
        rect(base - span, 140 + j, span * 2, 1, 1.26);
        set(base - s * span, 140 + j, 3.9);
      }
      polyline(
        [
          [120 + s * 15, 171],
          [120 + s * 17, 187],
          [120 + s * 17, 206],
          [120 + s * 23, 215],
        ],
        0.85,
      );
    }
    for (let k = -6; k <= 6; k++) {
      const len = Math.round((1 - Math.abs(k) / 7) * 16);
      rect(120 + k, 142 - len, 1, 2 * len + 1, k < 0 ? 8.23 : 6.1);
    }
    line(120, 126, 120, 158, 10);
    for (let y = 81; y <= 126; y++) {
      set(120, y, mix(field(120, y), 5.6, (y - 81) / 45));
    }
    glow(120, 141, 25, 2.45);
    star(119, 134, 3, 11);
    rect(119, 164, 3, 14, 6.42);
    star(120, 172, 1, 8.4);
    spire(149, 235, 65, 4);
    pennant(149, 158, 9, -1);
    cliffs(
      [
        [0, 232],
        [12, 245],
        [34, 261],
        [37, 324],
        [46, 374],
        [61, 394],
        [85, 363],
        [89, 298],
        [99, 275],
        [108, 226],
        [133, 218],
        [151, 209],
        [168, 180],
      ],
      1.24,
      2.05,
      -1,
    );
    for (let i = 0; i < 5; i++) {
      const x = 93 + i * 4;
      rect(x, 264 - i * 6, 7, 3, 1.93);
      rect(x, 264 - i * 6, 6, 1, 3.82);
    }
    glow(68, 379, 66, 2.25);
    for (let i = 0; i < 95; i++) {
      rect(36 + roll(55), 378 + roll(38), 1 + roll(9), 1, 3.05 + random() * 1.8);
    }
    woods(
      [
        [0, 311],
        [13, 329],
        [26, 383],
        [46, 407],
        [82, 401],
        [94, 350],
        [111, 332],
        [135, 314],
        [146, 289],
        [168, 254],
      ],
      1.08,
      80,
      39,
    );
  }

  woods(
    east
      ? [
          [0, 381],
          [21, 401],
          [54, 453],
          [76, 438],
          [98, 414],
          [116, 396],
          [139, 340],
          [168, 349],
        ]
      : [
          [0, 333],
          [33, 369],
          [64, 405],
          [76, 460],
          [101, 466],
          [135, 391],
          [168, 368],
        ],
    0.66,
    65,
    53,
  );
  for (let i = 0; i < 120; i++) {
    const x = roll(168);
    const y = 300 + roll(200);
    if (i % 16 === 0) star(x, y, 1, 6.1 + stars * 2);
    else set(x, y, 2.9 + random() * 3.2);
  }
  woods(
    east
      ? [
          [0, 451],
          [42, 479],
          [77, 494],
          [120, 432],
          [149, 419],
          [168, 403],
        ]
      : [
          [0, 417],
          [44, 448],
          [51, 483],
          [97, 501],
          [138, 447],
          [168, 441],
        ],
    0.07,
    70,
    88,
  );
  for (const [x, y, a] of east
    ? [
        [147, 437, 158],
        [127, 447, 104],
        [99, 485, 101],
        [19, 506, 84],
      ]
    : [
        [14, 450, 172],
        [41, 461, 100],
        [37, 445, 124],
        [129, 471, 87],
        [145, 469, 119],
      ]) {
    pine(x, y, a, 0.11);
  }
  for (let i = 0; i < 38; i++) {
    const x = roll(150) + 9;
    const y = 331 + roll(162);
    set(x, y, 3.46 + random() * 4);
    glow(x, y, 5, 1.42);
  }
  for (let y = 458; y < h; y++) {
    for (let x = 0; x < w; x++) {
      if (y > 493 + Math.cos(x * 0.033) * 12 + 3 * random()) set(x, y, 0.23);
    }
  }

  paint(colors, (v, x, y) => {
    const inner = east ? x : w - 1 - x;
    const falloff = clamp(inner / 78);
    const blend = falloff * falloff * (3 - 2 * falloff);
    const base = clamp((h - y) / 66);
    return v * base * blend * (0.87 + 0.04 * stars) * (0.86 + 0.14 * clamp(y / 71));
  });
}
