import type { AuthRequest, AuthResponse } from "../auth.generated.ts";

/** JS request shape; the generated codec alone owns Rust snake_case wire fields. */
export interface AuthBeginRequest {
  loginHint?: NativeBegin["login_hint"];
  provider: NativeBegin["provider"];
  scopes?: NativeBegin["scopes"];
}

/** Result of a successful interactive flow. */
export interface AuthBeginResult {
  accountId: NativeBeginResult["account_id"];
  grantedScopes: NativeBeginResult["granted_scopes"];
}

/** Override the finite reply wait through the existing WorkerLink call API. */
export interface AuthCallOptions {
  deadlineMs?: number;
}

/** An opaque host-session account selector and optional requested OAuth scopes. */
export interface AuthTokenRequest {
  accountId: NativeToken["account_id"];
  scopes?: NativeToken["scopes"];
}

/** Access token result; expiresAt is exact whole UTC UNIX seconds as bigint. */
export interface AuthTokenResult {
  accessToken: NativeTokenResult["access_token"];
  expiresAt: NativeTokenResult["expires_at"];
  tokenType: NativeTokenResult["token_type"];
}

type NativeBegin = Extract<AuthRequest, { variant: "Begin" }>;

type NativeBeginResult = Extract<AuthResponse, { variant: "Begin" }>;

type NativeToken = Extract<AuthRequest, { variant: "Token" }>;

type NativeTokenResult = Extract<AuthResponse, { variant: "Token" }>;
