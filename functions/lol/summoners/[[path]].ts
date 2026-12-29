import type { PagesContext } from "../../_lib/env";

export async function onRequestGet(context: PagesContext): Promise<Response> {
  if (!context.env.ASSETS) {
    return new Response("Not Found", { status: 404 });
  }
  const url = new URL("/summoner", context.request.url);
  return context.env.ASSETS.fetch(url);
}
