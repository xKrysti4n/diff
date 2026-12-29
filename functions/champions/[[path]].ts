import type { PagesContext } from "../_lib/env";

export async function onRequestGet(
  context: PagesContext<{ path?: string | string[] }>,
): Promise<Response> {
  if (!context.env.ASSETS) {
    return new Response("Not Found", { status: 404 });
  }
  const segments = Array.isArray(context.params.path)
    ? context.params.path.filter(Boolean)
    : context.params.path
      ? [context.params.path]
      : [];

  const target = segments.length === 0 ? "/champions-list" : "/champion";
  const url = new URL(target, context.request.url);
  return context.env.ASSETS.fetch(url);
}
