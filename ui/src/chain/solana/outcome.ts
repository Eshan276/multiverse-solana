// A landed transaction: its signature, logs and error. Program failures read as the NEAR panic text the screens
// already know (`InsufficientBalance(...)`, `Paused(trade)`): the program logs `Error: <text>` before failing.

export type TxOutcome = {
  signature: string;
  /** The program logs, as the RPC returns them. */
  logs: string[];
  /** The transaction error, null on success. */
  err: unknown | null;
  slot?: number;
};

export function txHash(o: TxOutcome | undefined): string | undefined {
  return o?.signature;
}

/** The program's own message from its logs: `Error: X` from the program, else Anchor's `Error Message: X.` */
export function programError(logs: readonly string[]): string | undefined {
  for (let i = logs.length - 1; i >= 0; i--) {
    const m = /^Program log: Error: (.*)$/.exec(logs[i] ?? "");
    if (m) return m[1];
  }
  for (let i = logs.length - 1; i >= 0; i--) {
    const m = /Error Message: (.*?)\.?$/.exec(logs[i] ?? "");
    if (m) return m[1];
  }
  for (let i = logs.length - 1; i >= 0; i--) {
    const m = /^Program log: (.*(?:failed|insufficient|Error).*)$/i.exec(logs[i] ?? "");
    if (m) return m[1];
  }
  return undefined;
}

/** Strips the transport's wrapping from a failure message. */
export function cleanError(message: string): string {
  let m = message.trim();
  m = m.replace(/^Simulation failed\.\s*/i, "").replace(/^Message:\s*/i, "");
  m = m.replace(/^Transaction simulation failed:\s*/i, "");
  m = m.replace(/^Error processing Instruction \d+:\s*/i, "");
  m = m.replace(/\s*Logs:[\s\S]*$/, "").replace(/\s*Catch the `SendTransactionError`[\s\S]*$/, "");
  return m.trim();
}

export function failureOf(o: TxOutcome): string | undefined {
  if (o.err === null || o.err === undefined) return undefined;
  return programError(o.logs) ?? cleanError(typeof o.err === "string" ? o.err : JSON.stringify(o.err));
}

export class TxError extends Error {
  hash?: string;
  constructor(message: string, hash?: string) {
    super(message);
    this.name = "TxError";
    this.hash = hash;
  }
}

/**
 * Throws a TxError for a failed transaction; returns its signature. `expectUsed` is NEAR's refund check: on Solana
 * a deposit moves exactly what it says or the whole transaction fails, so there is nothing to check.
 */
export function assertSuccess(o: TxOutcome, _opts: { expectUsed?: bigint | "nonzero"; contractId?: string } = {}): string {
  const failure = failureOf(o);
  if (failure) throw new TxError(failure, o.signature);
  return o.signature;
}

/** The text of a send that failed before landing (simulation): the program's message when the logs carry one. */
export function sendErrorText(e: unknown): string {
  const logs = (e as { logs?: string[] }).logs ?? (e as { transactionLogs?: string[] }).transactionLogs;
  const fromLogs = logs ? programError(logs) : undefined;
  if (fromLogs) return fromLogs;
  const raw = e instanceof Error ? e.message : String(e);
  return cleanError(raw) || raw;
}

// ---- SOL event helpers the proposal screens use; the catalogue is not on Solana yet, so nothing is reported ----

export type NepEvent = { standard: string; version?: string; event: string; data: Record<string, unknown>[] };
export const eventsOf = (_o: TxOutcome, _standard?: string): NepEvent[] => [];
export const createdProposalId = (_o: TxOutcome): number | undefined => undefined;
/** The market an opening's last transaction listed (`MarketOpened(proposal, market)` in the program log). */
export function openedMarketId(o: TxOutcome): number | undefined {
  for (const line of o.logs) {
    const m = /MarketOpened\((\d+), (\d+)\)/.exec(line);
    if (m) return Number(m[2]);
  }
  return undefined;
}
/** On Solana a pledge never opens the market by itself: anyone opens a ready proposal (its page's Open button). */
export function pledgeResult(o: TxOutcome): { pledged: boolean; openScheduled: boolean; openDeferred: string | undefined } {
  return { pledged: o.err === null || o.err === undefined, openScheduled: false, openDeferred: undefined };
}
export const pledgeReturnedLine = (_o: TxOutcome): string | undefined => undefined;
export const seedWithdrawnLine = (_o: TxOutcome): string | undefined => undefined;
