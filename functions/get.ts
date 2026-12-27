interface FeedbackEnv {
  DISCORD_WEBHOOK_URL?: string;
}

const DISCORD_WEBHOOK_PREFIXES = [
  "https://discord.com/api/webhooks/",
  "https://discordapp.com/api/webhooks/",
  "https://ptb.discord.com/api/webhooks/",
  "https://canary.discord.com/api/webhooks/",
];

const CATEGORIES: Record<string, { label: string; color: number }> = {
  bug: { label: "Bug Report", color: 0xe57373 },
  feature: { label: "Feature Request", color: 0x4ade80 },
  ui: { label: "UI / UX", color: 0x60a5fa },
  data: { label: "Data / Builds", color: 0xe6b968 },
  other: { label: "Feedback", color: 0xa1a1aa },
};

const DIAGNOSTIC_FIELDS: Array<[key: string, label: string]> = [
  ["appVersion", "App Version"],
  ["patch", "Patch"],
  ["phase", "Phase"],
  ["mode", "Mode"],
  ["lcu", "LCU"],
  ["os", "OS"],
];

const MAX_BODY_BYTES = 16 * 1024;
const MAX_MESSAGE_LENGTH = 4000;
const MAX_AUTHOR_LENGTH = 80;
const MAX_FIELD_LENGTH = 120;
const RATE_LIMIT_MAX = 5;
const RATE_LIMIT_TTL_SECONDS = 600;

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": "no-store",
    },
  });
}

function sanitizeText(value: unknown, maxLength: number): string {
  return typeof value === "string" ? value.trim().slice(0, maxLength) : "";
}

async function isRateLimited(request: Request): Promise<boolean> {
  const cache = (globalThis as { caches?: { default?: Cache } }).caches?.default;
  if (!cache) return false;
  const ip = request.headers.get("CF-Connecting-IP");
  if (!ip) return false;

  const key = new Request(
    `https://feedback-ratelimit.internal/${encodeURIComponent(ip)}`,
    { method: "GET" },
  );
  const hit = await cache.match(key);
  const count = hit ? Number.parseInt(await hit.text(), 10) || 0 : 0;
  if (count >= RATE_LIMIT_MAX) return true;

  await cache.put(
    key,
    new Response(String(count + 1), {
      headers: { "Cache-Control": `max-age=${RATE_LIMIT_TTL_SECONDS}` },
    }),
  );
  return false;
}

export async function onRequestPost(context: {
  request: Request;
  env: FeedbackEnv;
}): Promise<Response> {
  const { request, env } = context;

  const contentLength = Number.parseInt(
    request.headers.get("content-length") ?? "0",
    10,
  );
  if (Number.isFinite(contentLength) && contentLength > MAX_BODY_BYTES) {
    return json({ error: "Request is too large." }, 413);
  }

  let raw: string;
  try {
    raw = await request.text();
  } catch {
    return json({ error: "Could not read request body." }, 400);
  }
  if (raw.length > MAX_BODY_BYTES) {
    return json({ error: "Request is too large." }, 413);
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return json({ error: "Invalid JSON body." }, 400);
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    return json({ error: "Invalid request body." }, 400);
  }
  const data = parsed as Record<string, unknown>;

  const message = sanitizeText(data.message, MAX_MESSAGE_LENGTH);
  if (!message) {
    return json({ error: "Feedback message cannot be empty." }, 400);
  }
  const author = sanitizeText(data.author, MAX_AUTHOR_LENGTH) || "Anonymous";
  const categoryKey =
    typeof data.category === "string" && data.category in CATEGORIES
      ? data.category
      : "other";
  const category = CATEGORIES[categoryKey];

  const fields: Array<{ name: string; value: string; inline: boolean }> = [
    { name: "From", value: author, inline: true },
  ];
  if (
    data.diagnostics &&
    typeof data.diagnostics === "object" &&
    !Array.isArray(data.diagnostics)
  ) {
    const diagnostics = data.diagnostics as Record<string, unknown>;
    for (const [key, label] of DIAGNOSTIC_FIELDS) {
      const value = sanitizeText(diagnostics[key], MAX_FIELD_LENGTH);
      if (value) {
        fields.push({ name: label, value, inline: true });
      }
    }
  }

  const webhookUrl = env.DISCORD_WEBHOOK_URL?.trim();
  if (
    !webhookUrl ||
    !DISCORD_WEBHOOK_PREFIXES.some((prefix) => webhookUrl.startsWith(prefix))
  ) {
    return json({ error: "Feedback is temporarily unavailable." }, 503);
  }

  if (await isRateLimited(request)) {
    return json(
      { error: "Too many feedback submissions. Please wait a few minutes and try again." },
      429,
    );
  }

  const payload = {
    username: "diff Feedback",
    allowed_mentions: { parse: [] },
    embeds: [
      {
        title: category.label,
        description: message,
        color: category.color,
        fields,
        footer: { text: "diff League Companion" },
      },
    ],
  };

  try {
    const response = await fetch(webhookUrl, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (!response.ok) {
      return json({ error: "Feedback could not be delivered right now." }, 502);
    }
  } catch {
    return json({ error: "Feedback could not be delivered right now." }, 502);
  }

  return json({ ok: true });
}
