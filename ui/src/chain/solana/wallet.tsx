"use client";

// The wallet on Solana: the wallet adapter (Phantom, Solflare, Backpack and every other Wallet Standard wallet; a
// burner wallet on localnet), behind the NEAR app's WalletApi. `send` translates a Tx into the program's
// instructions (translate.ts), wraps them with the 256 KiB heap frame the program needs, signs, sends and confirms.

import { budget, Mv } from "@multiverse/sdk";
import { ConnectionProvider, useConnection, useWallet as useAdapter, WalletProvider as AdapterProvider } from "@solana/wallet-adapter-react";
import { useWalletModal, WalletModalProvider } from "@solana/wallet-adapter-react-ui";
import { UnsafeBurnerWalletAdapter } from "@solana/wallet-adapter-unsafe-burner";
import { Keypair, PublicKey, Transaction, type TransactionInstruction } from "@solana/web3.js";
import { useQueryClient } from "@tanstack/react-query";
import { createContext, useCallback, useContext, useMemo, type ReactNode } from "react";

import "@solana/wallet-adapter-react-ui/styles.css";

import { readSource } from "../data/client";
import { ENV } from "../env";
import { sendErrorText, TxError, type TxOutcome } from "./outcome";
import type { SolanaReadSource } from "./rpc";
import { translate } from "./translate";
import type { Tx } from "./tx";

export type WalletApi = {
  /** The connected wallet's address (base58). */
  accountId: string | null;
  /** True once a previous session has been restored (or found absent). */
  ready: boolean;
  connecting: boolean;
  /** Always false here: the ui has no design-fixture build (kept so code copied from web/ reads the same). */
  fixtures: boolean;
  connect: () => Promise<void>;
  disconnect: () => Promise<void>;
  /** Signs and sends one action (one transaction, or a few in order) and resolves with the last one's outcome. */
  send: (tx: Tx) => Promise<TxOutcome>;
  /** Unused (web's fixture persona picker). */
  picker: { open: boolean; close: () => void; choose: (persona: string) => void };
};

export const WalletContext = createContext<WalletApi | null>(null);

export function useWallet(): WalletApi {
  const ctx = useContext(WalletContext);
  if (!ctx) throw new Error("useWallet outside WalletProvider");
  return ctx;
}

/** The largest serialized transaction the cluster takes. */
const MAX_TX_BYTES = 1232;

const BURNER_KEY = "mv.localnet.burner";

/** The localnet burner, kept across page loads (the stock one makes a new key, and an empty wallet, on every load). */
class LocalnetBurner extends UnsafeBurnerWalletAdapter {
  override async connect(): Promise<void> {
    let kp: Keypair | undefined;
    try {
      const saved = window.localStorage.getItem(BURNER_KEY);
      if (saved) kp = Keypair.fromSecretKey(Uint8Array.from(JSON.parse(saved) as number[]));
    } catch {
      kp = undefined;
    }
    if (!kp) {
      kp = Keypair.generate();
      window.localStorage.setItem(BURNER_KEY, JSON.stringify(Array.from(kp.secretKey)));
    }
    (this as unknown as { _keypair: Keypair })._keypair = kp;
    this.emit("connect", kp.publicKey);
  }
}

export function WalletProvider({ children }: { children: ReactNode }) {
  const wallets = useMemo(() => (ENV.network === "localnet" ? [new LocalnetBurner()] : []), []);
  return (
    <ConnectionProvider endpoint={ENV.rpcUrls[0] ?? "http://127.0.0.1:8899"} config={{ commitment: "confirmed" }}>
      <AdapterProvider wallets={wallets} autoConnect>
        <WalletModalProvider>
          <SolanaWallet>{children}</SolanaWallet>
        </WalletModalProvider>
      </AdapterProvider>
    </ConnectionProvider>
  );
}

function fits(ixs: TransactionInstruction[], payer: PublicKey): boolean {
  const t = new Transaction();
  t.feePayer = payer;
  t.recentBlockhash = PublicKey.default.toBase58();
  t.add(...budget(), ...ixs);
  try {
    return t.serialize({ requireAllSignatures: false, verifySignatures: false }).length <= MAX_TX_BYTES;
  } catch {
    return false;
  }
}

function SolanaWallet({ children }: { children: ReactNode }) {
  const qc = useQueryClient();
  const { connection } = useConnection();
  const adapter = useAdapter();
  const modal = useWalletModal();
  const accountId = adapter.publicKey?.toBase58() ?? null;

  const connect = useCallback(async () => {
    modal.setVisible(true);
  }, [modal]);

  const disconnect = useCallback(async () => {
    await adapter.disconnect().catch(() => undefined);
    qc.removeQueries({ predicate: (q) => ["balances", "registration"].includes(String(q.queryKey[0])) });
  }, [adapter, qc]);

  const sendOne = useCallback(
    async (ixs: TransactionInstruction[]): Promise<TxOutcome> => {
      const owner = adapter.publicKey;
      if (!owner) throw new Error("Connect a wallet first.");
      const t = new Transaction();
      t.add(...budget(), ...ixs);
      const latest = await connection.getLatestBlockhash("confirmed");
      t.feePayer = owner;
      t.recentBlockhash = latest.blockhash;
      let signature: string;
      try {
        signature = await adapter.sendTransaction(t, connection, { preflightCommitment: "confirmed" });
      } catch (e) {
        throw new TxError(sendErrorText(e));
      }
      await connection.confirmTransaction({ signature, ...latest }, "confirmed");
      const landed = await connection.getTransaction(signature, { commitment: "confirmed", maxSupportedTransactionVersion: 0 });
      return { signature, logs: landed?.meta?.logMessages ?? [], err: landed?.meta?.err ?? null, slot: landed?.slot };
    },
    [adapter, connection],
  );

  const send = useCallback(
    async (tx: Tx): Promise<TxOutcome> => {
      const owner = adapter.publicKey;
      if (!owner) throw new Error("Connect a wallet first.");
      const src = (await readSource()) as SolanaReadSource;
      const mv = new Mv(connection, { sol: new PublicKey(ENV.solId), usdc: new PublicKey(ENV.usdcId) });
      const { setup, main, after = [] } = await translate(tx, {
        mv,
        owner,
        programId: ENV.contractId,
        view: (method, args) => src.view(ENV.contractId, method, args),
        exists: async (keys) => (await connection.getMultipleAccountsInfo(keys, "confirmed")).map((a) => a !== null),
      });
      if (setup.length + main.length === 0) throw new Error("Nothing to do.");
      let outcome: TxOutcome;
      if (fits([...setup, ...main], owner)) {
        outcome = await sendOne([...setup, ...main]);
      } else {
        // the accounts first, then the action
        if (setup.length > 0) {
          const first = await sendOne(setup);
          if (first.err) return first;
        }
        if (!fits(main, owner)) throw new Error("This action is too large for one Solana transaction; try a smaller one.");
        outcome = await sendOne(main);
      }
      // follow-up transactions (an opening's pools), each after the one before landed
      for (const group of after) {
        if (outcome.err) break;
        if (fits(group, owner)) {
          outcome = await sendOne(group);
        } else {
          for (const ix of group) {
            outcome = await sendOne([ix]);
            if (outcome.err) break;
          }
        }
      }
      src.invalidate();
      return outcome;
    },
    [adapter, connection],
  );

  const value = useMemo<WalletApi>(
    () => ({
      accountId,
      ready: !adapter.connecting,
      connecting: adapter.connecting,
      fixtures: false,
      connect,
      disconnect,
      send,
      picker: { open: false, close: () => undefined, choose: () => undefined },
    }),
    [accountId, adapter.connecting, connect, disconnect, send],
  );
  return <WalletContext.Provider value={value}>{children}</WalletContext.Provider>;
}
