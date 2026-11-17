// The two demo loans the guide draws (ui /docs/, "A worked example"), as on the NEAR staging seed:
//   Alice: 20 SOL, keeps SOL in Ships·Cuts and sells it into USDC in the other three worlds straight into Normal-tier
//          collateral, then borrows 80% of her limit;
//   Carl:  40 SOL posted plain in the Normal tier (the one Bob supplies), borrows 90% of his limit.
// Borrowing needs the world pools' averages to be `min_age_sec` old (60 s on localnet with --min-age 60).
import { loanPda, ledgerPda, userPda, type Mv, poolPda, roundDownToStep, TIER_CODE, type Tier, USDC_DECIMALS } from "@multiverse/sdk";
import { getOrCreateAssociatedTokenAccount, transfer } from "@solana/spl-token";
import type { Keypair, PublicKey } from "@solana/web3.js";

import { fmt2 } from "./demo.ts";
import type { Views } from "./engine.ts";
import { airdrop, connection, ensureFunded, exists, NETWORK, send } from "./env.ts";

const e18 = (n: bigint): bigint => n * 10n ** 18n;
export const ALICE_LOAN_SOL = e18(20n);
export const CARL_SOL = e18(40n);
/** Ships·Cuts is world 0: Alice sells in worlds 1, 2 and 3. */
const MASK_FEARED = 0b1110;

type AccountView = { debt: string; max_borrow: string; health_factor: string | null };

const accountView = (views: Views, sid: bigint, who: PublicKey, tier: Tier): AccountView =>
  views.view<{ account: AccountView }>("borrow_view", { scenario_id: Number(sid), account_id: who.toBase58(), tier }).account;

async function poolsOf(views: Views, sid: bigint): Promise<PublicKey[]> {
  return views.view<{ pool_ids: number[] }>("get_scenario", { scenario_id: Number(sid) }).pool_ids.map((id) => poolPda(id));
}

async function fund(mv: Mv, owner: Keypair, who: Keypair, sol: bigint): Promise<void> {
  if (NETWORK === "localnet") {
    if ((await connection.getBalance(who.publicKey)) < 1e9) await airdrop(who.publicKey, 10);
  } else await ensureFunded(who.publicKey, 0.1);
  if (!(await exists(userPda(who.publicKey)))) await send(mv, [await mv.openUser(who.publicKey)], [who], "account");
  await getOrCreateAssociatedTokenAccount(connection, owner, mv.mint("usdc"), who.publicKey);
  const ata = await getOrCreateAssociatedTokenAccount(connection, owner, mv.mint("sol"), who.publicKey);
  if (ata.amount < sol / 10n ** 9n) await transfer(connection, owner, mv.ata(owner.publicKey, "sol"), ata.address, owner, sol / 10n ** 9n - ata.amount);
}

async function borrowShare(mv: Mv, views: Views, who: Keypair, name: string, sid: bigint, tier: Tier, shareBps: bigint): Promise<string> {
  await views.refresh();
  const max = BigInt(accountView(views, sid, who.publicKey, tier).max_borrow);
  const amount = roundDownToStep((max * shareBps) / 10_000n, USDC_DECIMALS);
  if (amount === 0n) throw new Error(`${name}: nothing to borrow (max ${fmt2(max)}); are the pool averages old enough?`);
  await send(
    mv,
    [await mv.borrow(who.publicKey, sid, tier, amount, await poolsOf(views, sid)), await mv.withdraw(who.publicKey, "usdc", null)],
    [who],
    `${name}: borrow ${fmt2(amount)} USDC (${Number(shareBps) / 100}% of ${fmt2(max)}) in ${tier}`,
  );
  await views.refresh();
  const hf = accountView(views, sid, who.publicKey, tier).health_factor;
  return `${name} ${tier}: ${fmt2(amount)} USDC, HF ${hf ? fmt2(BigInt(hf)) : "inf"}`;
}

/** Opens Alice's and Carl's loans on `sid` unless they already owe something. */
export async function seedLoans(mv: Mv, views: Views, owner: Keypair, sid: bigint, alice: Keypair, carl: Keypair): Promise<string[]> {
  const notes: string[] = [];
  await views.refresh();
  if (BigInt(accountView(views, sid, alice.publicKey, "normal").debt) === 0n) {
    await fund(mv, owner, alice, ALICE_LOAN_SOL);
    const ixs = [];
    if (!(await exists(ledgerPda(sid, alice.publicKey)))) ixs.push(await mv.openLedger(sid, alice.publicKey));
    if (!(await exists(loanPda(sid, TIER_CODE.normal, alice.publicKey)))) ixs.push(await mv.openLoan(alice.publicKey, sid, "normal"));
    ixs.push(
      await mv.deposit(alice.publicKey, "sol", ALICE_LOAN_SOL / 10n ** 9n),
      await mv.conditionalTrade(alice.publicKey, sid, {
        buy: false,
        amount: ALICE_LOAN_SOL,
        mask: MASK_FEARED,
        plans: [[], [], [], []],
        minOut: [0n, 0n, 0n, 0n],
        toLending: true,
        tier: "normal",
        pools: await poolsOf(views, sid),
      }),
    );
    await send(mv, ixs, [alice], `alice: sell ${fmt2(ALICE_LOAN_SOL)} SOL outside Ships·Cuts into Normal collateral`);
    notes.push(await borrowShare(mv, views, alice, "alice", sid, "normal", 8_000n));
  }
  if (BigInt(accountView(views, sid, carl.publicKey, "normal").debt) === 0n) {
    await fund(mv, owner, carl, CARL_SOL);
    const ixs = [];
    if (!(await exists(loanPda(sid, TIER_CODE.normal, carl.publicKey)))) ixs.push(await mv.openLoan(carl.publicKey, sid, "normal"));
    ixs.push(
      await mv.deposit(carl.publicKey, "sol", CARL_SOL / 10n ** 9n),
      await mv.depositCollateral(carl.publicKey, sid, "normal", { kind: "real", asset: "sol" }, CARL_SOL),
    );
    await send(mv, ixs, [carl], `carl: post ${fmt2(CARL_SOL)} SOL in Normal`);
    notes.push(await borrowShare(mv, views, carl, "carl", sid, "normal", 9_000n));
  }
  return notes;
}
