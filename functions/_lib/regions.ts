export interface RegionInfo {
  slug: string;
  label: string;
  platform: string;
  accountRegional: "europe" | "americas" | "asia";
  matchRegional: "europe" | "americas" | "asia" | "sea";
}

export const REGIONS: Record<string, RegionInfo> = {
  eune: {
    slug: "eune",
    label: "EUNE",
    platform: "eun1",
    accountRegional: "europe",
    matchRegional: "europe",
  },
  euw: {
    slug: "euw",
    label: "EUW",
    platform: "euw1",
    accountRegional: "europe",
    matchRegional: "europe",
  },
  na: {
    slug: "na",
    label: "NA",
    platform: "na1",
    accountRegional: "americas",
    matchRegional: "americas",
  },
  kr: {
    slug: "kr",
    label: "KR",
    platform: "kr",
    accountRegional: "asia",
    matchRegional: "asia",
  },
  jp: {
    slug: "jp",
    label: "JP",
    platform: "jp1",
    accountRegional: "asia",
    matchRegional: "asia",
  },
  br: {
    slug: "br",
    label: "BR",
    platform: "br1",
    accountRegional: "americas",
    matchRegional: "americas",
  },
  lan: {
    slug: "lan",
    label: "LAN",
    platform: "la1",
    accountRegional: "americas",
    matchRegional: "americas",
  },
  las: {
    slug: "las",
    label: "LAS",
    platform: "la2",
    accountRegional: "americas",
    matchRegional: "americas",
  },
  oce: {
    slug: "oce",
    label: "OCE",
    platform: "oc1",
    accountRegional: "asia",
    matchRegional: "sea",
  },
  tr: {
    slug: "tr",
    label: "TR",
    platform: "tr1",
    accountRegional: "europe",
    matchRegional: "europe",
  },
  ru: {
    slug: "ru",
    label: "RU",
    platform: "ru",
    accountRegional: "europe",
    matchRegional: "europe",
  },
  me: {
    slug: "me",
    label: "ME",
    platform: "me1",
    accountRegional: "europe",
    matchRegional: "europe",
  },
  sg: {
    slug: "sg",
    label: "SG",
    platform: "sg2",
    accountRegional: "asia",
    matchRegional: "sea",
  },
  tw: {
    slug: "tw",
    label: "TW",
    platform: "tw2",
    accountRegional: "asia",
    matchRegional: "sea",
  },
  vn: {
    slug: "vn",
    label: "VN",
    platform: "vn2",
    accountRegional: "asia",
    matchRegional: "sea",
  },
};

const PLATFORM_ALIAS: Record<string, string> = Object.fromEntries(
  Object.values(REGIONS).map((r) => [r.platform, r.slug]),
);

export function resolveRegion(input: string | undefined): RegionInfo | null {
  if (!input) return null;
  const key = input.trim().toLowerCase();
  if (key in REGIONS) return REGIONS[key];
  const mapped = PLATFORM_ALIAS[key];
  return mapped ? REGIONS[mapped] : null;
}

/**
 * Parses a Riot ID from URL slugs like `Krysti4n-2137` or `Krysti4n#2137`.
 * Uses the LAST hyphen when `#` is absent so names containing hyphens still parse.
 */
export function parseRiotIdParam(raw: string | undefined): {
  gameName: string;
  tagLine: string;
  riotIdLower: string;
} | null {
  if (!raw) return null;
  let decoded: string;
  try {
    decoded = decodeURIComponent(raw).trim();
  } catch {
    return null;
  }

  let gameName = "";
  let tagLine = "";
  const hashIdx = decoded.lastIndexOf("#");
  if (hashIdx > 0 && hashIdx < decoded.length - 1) {
    gameName = decoded.slice(0, hashIdx).trim();
    tagLine = decoded.slice(hashIdx + 1).trim();
  } else {
    const dashIdx = decoded.lastIndexOf("-");
    if (dashIdx > 0 && dashIdx < decoded.length - 1) {
      gameName = decoded.slice(0, dashIdx).trim();
      tagLine = decoded.slice(dashIdx + 1).trim();
    }
  }

  if (
    gameName.length < 1 ||
    gameName.length > 32 ||
    tagLine.length < 1 ||
    tagLine.length > 16
  ) {
    return null;
  }

  return {
    gameName,
    tagLine,
    riotIdLower: `${gameName.toLowerCase()}#${tagLine.toLowerCase()}`,
  };
}
