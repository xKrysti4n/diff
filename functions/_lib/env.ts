// Minimal Cloudflare Pages / D1 / R2 ambient bindings so `functions/` deploys
// cleanly on Cloudflare Pages without requiring a separate npm build step.

export interface D1Meta {
  changes?: number;
  duration?: number;
  last_row_id?: number;
}

export interface D1Result<T = Record<string, unknown>> {
  results: T[];
  success: boolean;
  meta: D1Meta;
}

export interface D1PreparedStatement {
  bind(...values: unknown[]): D1PreparedStatement;
  first<T = Record<string, unknown>>(column?: string): Promise<T | null>;
  all<T = Record<string, unknown>>(): Promise<D1Result<T>>;
  run(): Promise<D1Result>;
}

export interface D1Database {
  prepare(query: string): D1PreparedStatement;
  batch<T = Record<string, unknown>>(statements: D1PreparedStatement[]): Promise<D1Result<T>[]>;
}

export interface R2HTTPMetadata {
  contentType?: string;
  contentEncoding?: string;
  cacheControl?: string;
}

export interface R2Object {
  key: string;
  size: number;
  etag: string;
  httpEtag: string;
  uploaded: Date;
  httpMetadata?: R2HTTPMetadata;
  customMetadata?: Record<string, string>;
}

export interface R2ObjectBody extends R2Object {
  body: ReadableStream<Uint8Array>;
  text(): Promise<string>;
  json<T = unknown>(): Promise<T>;
  arrayBuffer(): Promise<ArrayBuffer>;
}

export interface R2PutOptions {
  httpMetadata?: R2HTTPMetadata;
  customMetadata?: Record<string, string>;
}

export interface R2Bucket {
  get(key: string): Promise<R2ObjectBody | null>;
  head(key: string): Promise<R2Object | null>;
  put(
    key: string,
    value: string | ArrayBuffer | ArrayBufferView | ReadableStream<Uint8Array>,
    options?: R2PutOptions,
  ): Promise<R2Object | null>;
}

export interface ApiEnv {
  ASSETS?: {
    fetch(input: Request | URL | string): Promise<Response>;
  };
  DB?: D1Database;
  STORAGE?: R2Bucket;
  RIOT_API_KEY?: string;
  META_PUBLISH_TOKEN?: string;
  DISCORD_WEBHOOK_URL?: string;
  GITHUB_REPOSITORY?: string;
  /** Optional override for refresh cooldown in seconds (default: 120). */
  PROFILE_REFRESH_COOLDOWN_SEC?: string;
  /** Optional cap on new matches fetched per refresh click (default: 10). */
  PROFILE_MAX_NEW_MATCHES?: string;
}

export interface PagesContext<P extends Record<string, string | string[]> = Record<string, string>> {
  request: Request;
  env: ApiEnv;
  params: P;
}
