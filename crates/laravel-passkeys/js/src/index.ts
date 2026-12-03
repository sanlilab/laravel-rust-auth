/**
 * Browser helpers for `laravel-passkeys`, the Rust crate. Optional: any WebAuthn client that speaks
 * the crate's JSON works with it.
 *
 * Each helper asks your server for options, runs the browser's WebAuthn ceremony, and posts the
 * result back, converting between WebAuthn's binary fields and the base64url JSON the server
 * speaks. The crate provides no routes, so every helper takes the URLs of your own routes.
 */

/** Options shared by every helper. */
export interface PasskeyRequestOptions {
  /** Extra headers for every request, such as a CSRF token your app sends its own way. */
  headers?: Record<string, string>;
}

/** What {@link registerPasskey} takes. */
export interface RegisterOptions extends PasskeyRequestOptions {
  /** The URL of your route that answers with registration options, such as `handlers::options`. */
  optionsUrl: string;
  /** The URL of your route that stores the new passkey, such as `handlers::store`. */
  url: string;
  /** What the user calls the passkey. The server names it `Passkey` when it's left out. */
  name?: string;
}

/** What {@link loginWithPasskey} takes. */
export interface LoginOptions extends PasskeyRequestOptions {
  /** The URL of your route that answers with login options, such as `handlers::login_options`. */
  optionsUrl: string;
  /** The URL of your route that verifies the passkey, such as `handlers::login`. */
  url: string;
  /** Remember the user with a cookie after they log in. Defaults to `false`. */
  remember?: boolean;
  /**
   * Offer passkeys in the browser's autofill instead of a dialog. The page needs an input with
   * `autocomplete="username webauthn"`. Defaults to `false`.
   */
  autofill?: boolean;
  /** Cancels a pending ceremony, such as an autofill request when the user picks a password. */
  signal?: AbortSignal;
}

/** A passkey the server stored, as `handlers::store` answers. */
export interface RegisteredPasskey {
  id: number;
  name: string;
  created_at: string;
  last_used_at: string | null;
}

/** The answer to a passkey login, as `handlers::login` answers. */
export interface LoginResponse {
  /** Whether the passkey verified but the user still owes a two-factor code, so nobody is logged in yet. */
  two_factor: boolean;
}

/**
 * The server refused a passkey request, or the browser returned no passkey. When the browser ends
 * the ceremony itself, such as when the user cancels it, the helpers throw its `DOMException`.
 */
export class PasskeyError extends Error {
  constructor(
    message: string,
    /** The HTTP status, when the server refused. */
    readonly status?: number,
  ) {
    super(message);
    this.name = "PasskeyError";
  }
}

/** Whether this browser can use passkeys at all. */
export function browserSupportsPasskeys(): boolean {
  return typeof window !== "undefined" && typeof window.PublicKeyCredential === "function";
}

/** Whether this browser can offer passkeys in its autofill, for `loginWithPasskey({ autofill: true })`. */
export async function browserSupportsAutofill(): Promise<boolean> {
  return (
    browserSupportsPasskeys() &&
    typeof PublicKeyCredential.isConditionalMediationAvailable === "function" &&
    (await PublicKeyCredential.isConditionalMediationAvailable())
  );
}

/**
 * Registers a passkey for the logged-in user, and returns it as the server stored it.
 *
 * ```ts
 * const passkey = await registerPasskey({
 *   optionsUrl: "/user/passkeys/options",
 *   url: "/user/passkeys",
 *   name: "MacBook",
 * });
 * ```
 */
export async function registerPasskey(options: RegisterOptions): Promise<RegisteredPasskey> {
  const { optionsUrl, url } = urls("registerPasskey", options);
  const { publicKey } = await send<{ publicKey: JsonCreationOptions }>(optionsUrl, undefined, options);

  const credential = await navigator.credentials.create({
    publicKey: {
      ...publicKey,
      challenge: fromBase64Url(publicKey.challenge),
      user: { ...publicKey.user, id: fromBase64Url(publicKey.user.id) },
      excludeCredentials: (publicKey.excludeCredentials ?? []).map(toDescriptor),
    },
  });

  return send<RegisteredPasskey>(
    url,
    { name: options.name, credential: registrationToJson(asPublicKey(credential)) },
    options,
  );
}

/**
 * Logs in with any passkey the user has for this site, and returns the server's answer. Where to go
 * next is yours to pick, since only your application knows its URLs.
 *
 * ```ts
 * const { two_factor } = await loginWithPasskey({
 *   optionsUrl: "/login/passkey/options",
 *   url: "/login/passkey",
 *   remember: true,
 * });
 * window.location.assign(two_factor ? "/two-factor-challenge" : "/dashboard");
 * ```
 */
export async function loginWithPasskey(options: LoginOptions): Promise<LoginResponse> {
  const { optionsUrl, url } = urls("loginWithPasskey", options);
  const { publicKey } = await send<{ publicKey: JsonRequestOptions }>(optionsUrl, undefined, options);

  const request: CredentialRequestOptions = {
    publicKey: {
      ...publicKey,
      challenge: fromBase64Url(publicKey.challenge),
      allowCredentials: (publicKey.allowCredentials ?? []).map(toDescriptor),
    },
  };
  if (options.autofill) {
    request.mediation = "conditional";
  }
  if (options.signal) {
    request.signal = options.signal;
  }

  const credential = await navigator.credentials.get(request);

  return send<LoginResponse>(
    url,
    { credential: assertionToJson(asPublicKey(credential)), remember: options.remember ?? false },
    options,
  );
}

/** The two URLs a helper calls, checked for callers without TypeScript. */
function urls(helper: string, options: { optionsUrl?: unknown; url?: unknown } | undefined) {
  const describe = { optionsUrl: "your route that answers with options", url: "your route that takes the passkey" };
  for (const field of ["optionsUrl", "url"] as const) {
    const value = options?.[field];
    if (typeof value !== "string" || value === "") {
      throw new TypeError(`${helper} needs \`${field}\`, the URL of ${describe[field]}. The package has no default URLs.`);
    }
  }

  return { optionsUrl: options?.optionsUrl as string, url: options?.url as string };
}

interface JsonDescriptor {
  type: PublicKeyCredentialType;
  id: string;
  transports?: AuthenticatorTransport[];
}

type JsonCreationOptions = Omit<PublicKeyCredentialCreationOptions, "challenge" | "user" | "excludeCredentials"> & {
  challenge: string;
  user: Omit<PublicKeyCredentialUserEntity, "id"> & { id: string };
  excludeCredentials?: JsonDescriptor[];
};

type JsonRequestOptions = Omit<PublicKeyCredentialRequestOptions, "challenge" | "allowCredentials"> & {
  challenge: string;
  allowCredentials?: JsonDescriptor[];
};

async function send<T>(url: string, body: unknown, options: PasskeyRequestOptions): Promise<T> {
  const response = await fetch(url, {
    method: "POST",
    credentials: "same-origin",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      ...csrfHeaders(),
      ...options.headers,
    },
    body: body === undefined ? null : JSON.stringify(body),
  });

  if (!response.ok) {
    const failure = (await response.json().catch(() => ({}))) as { message?: string };
    throw new PasskeyError(failure.message ?? response.statusText, response.status);
  }

  return (await response.json()) as T;
}

/** Laravel puts the CSRF token in the `XSRF-TOKEN` cookie, and may render it in a meta tag. */
function csrfHeaders(): Record<string, string> {
  const cookie = document.cookie
    .split("; ")
    .find((entry) => entry.startsWith("XSRF-TOKEN="))
    ?.slice("XSRF-TOKEN=".length);
  if (cookie) {
    return { "X-XSRF-TOKEN": decodeURIComponent(cookie) };
  }

  const meta = document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content;

  return meta ? { "X-CSRF-TOKEN": meta } : {};
}

function asPublicKey(credential: Credential | null): PublicKeyCredential {
  if (!(credential instanceof PublicKeyCredential)) {
    throw new PasskeyError("The browser didn't return a passkey.");
  }

  return credential;
}

function registrationToJson(credential: PublicKeyCredential) {
  const response = credential.response as AuthenticatorAttestationResponse;

  return {
    id: credential.id,
    rawId: toBase64Url(credential.rawId),
    type: credential.type,
    response: {
      attestationObject: toBase64Url(response.attestationObject),
      clientDataJSON: toBase64Url(response.clientDataJSON),
      transports: response.getTransports?.() ?? [],
    },
    clientExtensionResults: credential.getClientExtensionResults(),
  };
}

function assertionToJson(credential: PublicKeyCredential) {
  const response = credential.response as AuthenticatorAssertionResponse;

  return {
    id: credential.id,
    rawId: toBase64Url(credential.rawId),
    type: credential.type,
    response: {
      authenticatorData: toBase64Url(response.authenticatorData),
      clientDataJSON: toBase64Url(response.clientDataJSON),
      signature: toBase64Url(response.signature),
      userHandle: response.userHandle ? toBase64Url(response.userHandle) : null,
    },
    clientExtensionResults: credential.getClientExtensionResults(),
  };
}

function toDescriptor(descriptor: JsonDescriptor): PublicKeyCredentialDescriptor {
  return { ...descriptor, id: fromBase64Url(descriptor.id) };
}

function fromBase64Url(text: string): ArrayBuffer {
  const base64 = text.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(text.length / 4) * 4, "=");
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index++) {
    bytes[index] = binary.charCodeAt(index);
  }

  return bytes.buffer;
}

function toBase64Url(buffer: ArrayBuffer): string {
  let binary = "";
  for (const byte of new Uint8Array(buffer)) {
    binary += String.fromCharCode(byte);
  }

  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}
