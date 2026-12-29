interface LatestEnv {
  GITHUB_REPOSITORY?: string;
}

const FALLBACK_REPO = "xKrysti4n/diff";
const CACHE_SECONDS = 300;

function jsonResponse(body: string, status: number, cacheSeconds: number): Response {
  return new Response(body, {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      "cache-control": `public, max-age=${cacheSeconds}`,
      "access-control-allow-origin": "*",
      "x-content-type-options": "nosniff",
    },
  });
}

export async function onRequestGet(context: {
  request: Request;
  env: LatestEnv;
}): Promise<Response> {
  const repo = context.env.GITHUB_REPOSITORY?.trim() || FALLBACK_REPO;
  const upstream = `https://github.com/${repo}/releases/latest/download/latest.json`;
  try {
    const response = await fetch(upstream, {
      headers: {
        "user-agent": "diff-website",
        accept: "application/json",
      },
    });
    if (!response.ok) {
      return jsonResponse(
        JSON.stringify({ error: "Release manifest is temporarily unavailable." }),
        502,
        0,
      );
    }
    const body = await response.text();
    return jsonResponse(body, 200, CACHE_SECONDS);
  } catch {
    return jsonResponse(
      JSON.stringify({ error: "Release manifest is temporarily unavailable." }),
      502,
      0,
    );
  }
}
