/**
 * Step-up confirmation: some admin calls need a short-lived token that proves the identity again.
 *
 * The token lives only in this module's memory. Never write it to storage, a cookie, a URL or a log.
 */

export interface StepUpGrant {
  step_up_token: string;
  /** Seconds. */
  expires_in: number;
}

/** Asks the user to confirm. Resolves `null` on cancel. `signal` aborts when the request is void. */
export type StepUpPrompt = (signal: AbortSignal) => Promise<StepUpGrant | null>;

let current: { token: string; expiresAt: number } | null = null;
let expiry: ReturnType<typeof setTimeout> | undefined;
let prompt: StepUpPrompt | null = null;
let pending: { result: Promise<string | null>; controller: AbortController } | null = null;

export function dropStepUpToken(): void {
  clearTimeout(expiry);
  current = null;
}

function cancelPending(): void {
  pending?.controller.abort();
  pending = null;
}

/** Call when the user changes: drops the token and cancels an open confirmation. */
export function resetStepUp(): void {
  dropStepUpToken();
  cancelPending();
}

export function stepUpToken(): string | null {
  // The clock check covers a timer delayed by a suspended tab.
  if (current && Date.now() >= current.expiresAt) dropStepUpToken();
  return current?.token ?? null;
}

function keep({ step_up_token, expires_in }: StepUpGrant): void {
  dropStepUpToken();
  current = { token: step_up_token, expiresAt: Date.now() + expires_in * 1000 };
  expiry = setTimeout(dropStepUpToken, expires_in * 1000);
}

/** Registers the dialog. Returns the function that removes it. */
export function registerStepUpPrompt(next: StepUpPrompt): () => void {
  prompt = next;
  return () => {
    if (prompt !== next) return;
    prompt = null;
    cancelPending();
  };
}

/** Gets a new token from the user. Concurrent callers share one dialog. `null`: cancelled or no dialog. */
export function askStepUp(): Promise<string | null> {
  if (pending) return pending.result;
  if (!prompt) return Promise.resolve(null);
  const ask = prompt;
  const controller = new AbortController();
  const { signal } = controller;
  const result = new Promise<string | null>((resolve) => {
    signal.addEventListener("abort", () => resolve(null));
    void ask(signal).then((grant) => {
      // A grant that arrives after a reset belongs to the previous user: discard it.
      if (signal.aborted) return;
      if (grant) keep(grant);
      if (pending?.controller === controller) pending = null;
      resolve(grant?.step_up_token ?? null);
    });
  });
  pending = { result, controller };
  return result;
}
