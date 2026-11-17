"use client";

import { useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { CONTRACT_ID } from "../data/client";
import type { AppConfig } from "../domain";
import { assertSuccess, type TxOutcome } from "../solana/outcome";
import { storageDeposit, type Tx } from "../solana/tx";
import { useWallet } from "../solana/wallet";
import type { Asset, StorageBounds } from "../types";
import { TOP_UP } from "../storage-floor";
import { nearToYocto } from "../units";

/** What an action needs before it can run: a NEP-145 balance on Multiverse, and accounts on the payout tokens. */
export type Needs = { contract?: boolean; tokens?: Asset[] };

/** Never register with less than this on Multiverse: positions, orders and collateral lists all take storage. */
const MIN_CONTRACT_DEPOSIT = nearToYocto("0.1");

export type Step = (label: string) => void;

/** The first NEP-145 deposit on Multiverse: the contract's minimum, and never less than 0.1 SOL. */
export function registerTx(bounds: StorageBounds): Tx {
  const min = BigInt(bounds.min);
  return storageDeposit(CONTRACT_ID, min > MIN_CONTRACT_DEPOSIT ? min : MIN_CONTRACT_DEPOSIT, false);
}

/**
 * Sends one transaction and checks it did what was asked (see assertSuccess), then refreshes every query. Returns
 * the transaction hash.
 */
export function useSubmit() {
  const wallet = useWallet();
  const qc = useQueryClient();
  return useCallback(
    async (tx: Tx, expectUsed?: bigint | "nonzero", onOutcome?: (o: TxOutcome) => void): Promise<string> => {
      const outcome = await wallet.send(tx);
      // A transfer call always has to be checked for a refund, even where the caller did not say how much.
      const isTransferCall = tx.actions.some((a) => a.params.methodName === "ft_transfer_call");
      const hash = assertSuccess(outcome, { expectUsed: expectUsed ?? (isTransferCall ? "nonzero" : undefined), contractId: CONTRACT_ID });
      onOutcome?.(outcome);
      void qc.invalidateQueries();
      return hash;
    },
    [wallet, qc],
  );
}

/**
 * NEAR needed storage registrations before an action. On Solana the wallet opens the accounts an action needs (the
 * user record, ledgers, loans, token accounts) in the action's own transaction, so there is nothing to run first.
 */
export function useEnsureRegistered(_config: AppConfig | undefined) {
  return useCallback(async (_needs: Needs | undefined, _step: Step, _cfg?: AppConfig) => undefined, []);
}

/** Kept for the screens that offer a storage top-up; on Solana it only opens the user record if it is missing. */
export { TOP_UP };
export const topUpTx = () => storageDeposit(CONTRACT_ID, TOP_UP, false);
