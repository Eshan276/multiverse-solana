//! End to end on the built program: setup, a 4-world market with pools, a conditional sale, lending against
//! real SOL, the order book, the Root LP, resolution and redemption, and withdrawal back to the wallet.

mod common;

use anchor_lang::prelude::Pubkey;
use common::*;
use common::WAD;
use multiverse::logic::lending::Receive;
use multiverse::logic::router::PlanFill;
use multiverse::state::*;
use solana_signer::Signer;

const SOL: u128 = WAD;
const USDC: u128 = WAD;

struct World {
    env: Env,
    admin: User,
    market: u64,
    events: [u64; 2],
}

/// A 4-world market (two events) with a world pool per world at 150 USDC/SOL and the three odds pools.
fn world() -> World {
    let mut env = Env::new();
    let admin = env.admin_user(10_000, 10_000_000);
    env.deposit(&admin, 2_000, 2_000_000);
    let e1 = env.create_event("Will A happen?");
    let e2 = env.create_event("Will B happen?");
    let market = env.create_market(&[e1, e2]);
    env.open_ledger(&admin, market);
    let singles = [1u8, 2, 4, 8];
    env.split(&admin, market, Asset::Sol, 0xF, &singles, 1_000 * SOL);
    env.split(&admin, market, Asset::Usdc, 0xF, &singles, 500_000 * USDC);
    env.split(&admin, market, Asset::Usdc, 0xF, &[0x3, 0xC], 100_000 * USDC);
    for w in 0..4u8 {
        env.create_pool(market, PoolKind::Within { world: w }, 400 * SOL, 60_000 * USDC);
    }
    env.create_pool(market, PoolKind::Between { mask0: 0x3, mask1: 0xC }, 50_000 * USDC, 50_000 * USDC);
    env.create_pool(market, PoolKind::Between { mask0: 0x1, mask1: 0x2 }, 50_000 * USDC, 50_000 * USDC);
    env.create_pool(market, PoolKind::Between { mask0: 0x4, mask1: 0x8 }, 50_000 * USDC, 50_000 * USDC);
    env.check_backing(market);
    World {
        env,
        admin,
        market,
        events: [e1, e2],
    }
}

fn router_accounts(_env: &Env, u: &User, market: u64, loan: Option<Pubkey>) -> multiverse::accounts::RouterAction {
    multiverse::accounts::RouterAction {
        config: config_pda(),
        market: market_pda(market),
        user: user_pda(&u.pk()),
        ledger: ledger_pda(market, &u.pk()),
        loan,
        owner: u.pk(),
    }
}

#[test]
fn setup_and_pools() {
    let w = world();
    let m = w.env.market(w.market);
    assert_eq!(m.world_count, 4);
    assert_eq!(m.possible, 0xF);
    assert_eq!(m.pool_ids.len(), 7);
    assert_eq!(m.reserves[Asset::Sol.index()], 1_000 * SOL);
    let p = w.env.pool(1);
    assert_eq!(p.kind, PoolKind::Within { world: 0 });
    assert_eq!(p.amm.reserve0, 400 * SOL);
    let price = p.amm.to_math().price_wad().unwrap();
    assert_eq!(price, 150 * WAD);
    // The admin's ledger lost exactly what went into the pools.
    let l = w.env.ledger(w.market, &w.admin.pk());
    assert_eq!(l.balance(Asset::Sol, 1), 600 * SOL);
    assert_eq!(l.balance(Asset::Usdc, 1), 500_000 * USDC - 60_000 * USDC - 50_000 * USDC);
}

#[test]
fn deposit_split_merge_withdraw_round_trip() {
    let mut w = world();
    let bob = w.env.user_with(10, 1_000);
    w.env.open_ledger(&bob, w.market);
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 3_000_000_000);
    let split = w.env.split_ix(&bob, w.market, Asset::Sol, 0xF, &[0x3, 0xC], 3 * SOL);
    let kp = bob.kp.insecure_clone();
    w.env.ok(&[dep, split], &[&kp]);
    assert_eq!(w.env.ledger(w.market, &bob.pk()).balance(Asset::Sol, 0x3), 3 * SOL);
    assert_eq!(w.env.token_balance(&bob.sol_ata), 7_000_000_000);
    let merge = ix(
        w.env.verse_accounts(&bob, w.market),
        multiverse::instruction::Merge {
            asset: Asset::Sol,
            from_masks: vec![0x3, 0xC],
            to_mask: 0xF,
            amount: 3 * SOL,
        },
    );
    let out = w.env.withdraw_ix(&bob, Asset::Sol, None);
    w.env.ok(&[merge, out], &[&kp]);
    assert_eq!(w.env.token_balance(&bob.sol_ata), 10_000_000_000);
    assert!(w.env.ledger(w.market, &bob.pk()).entries.is_empty());
    w.env.check_backing(w.market);
    // A partition that does not cover fails with NEAR's detail.
    let bad = w.env.split_ix(&bob, w.market, Asset::Sol, 0xF, &[0x1, 0x2], SOL);
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 1_000_000_000);
    w.env.fails(&[dep, bad], &[&kp], "DoesNotCover");
}

#[test]
fn conditional_sell_and_swap_limits() {
    let mut w = world();
    let bob = w.env.user_with(10, 0);
    w.env.open_ledger(&bob, w.market);
    let kp = bob.kp.insecure_clone();
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 2_000_000_000);
    let sell = ix(
        router_accounts(&w.env, &bob, w.market, None),
        multiverse::instruction::ConditionalTrade {
            buy: false,
            amount: 2 * SOL,
            mask: 0x1,
            plans: vec![vec![]; 4],
            min_out: vec![290 * USDC, 0, 0, 0],
            to_lending: false,
            borrow: 0,
        },
    );
    let sell = with_remaining(sell, &[pool_pda(1)]);
    w.env.ok(&[dep, sell], &[&kp]);
    let l = w.env.ledger(w.market, &bob.pk());
    let got = l.balance(Asset::Usdc, 0x1);
    assert!(got > 290 * USDC && got < 300 * USDC, "got {got}");
    assert_eq!(l.balance(Asset::Sol, 0x2), 2 * SOL);
    assert_eq!(l.balance(Asset::Sol, 0x1), 0);
    // The pool moved and its TWAP and flow were written.
    let p = w.env.pool(1);
    // The 0.30% fee is kept apart from the reserves.
    assert_eq!(p.amm.reserve0 + p.amm.fees0, 402 * SOL);
    assert_eq!(p.amm.fees0, 2 * SOL * 3_000 / 1_000_000);
    assert_eq!(p.flow().count(), 1);
    w.env.check_backing(w.market);
    // Selling back with an impossible minimum fails.
    let pool = w.env.pool(2);
    let swap = w.env.swap_ix(&bob, &pool, true, SOL, 1_000 * USDC);
    w.env.fails(&[swap], &[&kp], "TooLittleReceived");
}

fn lending_ready(w: &mut World) -> User {
    // Prices trusted after a minute; any depth counts.
    let admin = w.env.admin.insecure_clone();
    let cfg = MarketPriceCfg {
        min_age_sec: 60,
        min_depth: WAD,
        reference: false,
        max_deviation: WAD / 10,
        max_haircut: WAD / 5,
    };
    let i = ix(
        multiverse::accounts::OwnerMarket {
            config: config_pda(),
            market: market_pda(w.market),
            owner: admin.pubkey(),
        },
        multiverse::instruction::SetMarketPriceConfig { cfg },
    );
    w.env.ok(&[i], &[&admin]);
    // Carol lends 50k USDC in the Normal tier.
    let carol = w.env.user_with(0, 100_000);
    w.env.deposit(&carol, 0, 50_000);
    let ck = carol.kp.insecure_clone();
    let open = ix(
        multiverse::accounts::OpenDeposit {
            market: market_pda(w.market),
            deposit: deposit_pda(w.market, 0, &carol.pk()),
            owner: carol.pk(),
            system_program: SYSTEM_PROGRAM,
        },
        multiverse::instruction::OpenDeposit { tier: 0 },
    );
    let supply = ix(
        multiverse::accounts::SupplyAction {
            config: config_pda(),
            market: market_pda(w.market),
            user: user_pda(&carol.pk()),
            deposit: deposit_pda(w.market, 0, &carol.pk()),
            owner: carol.pk(),
        },
        multiverse::instruction::Supply { amount: 50_000 * USDC },
    );
    w.env.ok(&[open, supply], &[&ck]);
    // Let the TWAP age; nudge each world pool so it has observations across the window.
    w.env.warp(120);
    carol
}

fn loan_accounts(w: &World, u: &User, with_ledger: bool) -> multiverse::accounts::LoanAction {
    multiverse::accounts::LoanAction {
        config: config_pda(),
        market: market_pda(w.market),
        user: user_pda(&u.pk()),
        ledger: with_ledger.then(|| ledger_pda(w.market, &u.pk())),
        loan: loan_pda(w.market, 0, &u.pk()),
        owner: u.pk(),
    }
}

#[test]
fn borrow_against_real_sol_and_repay() {
    let mut w = world();
    let _carol = lending_ready(&mut w);
    let bob = w.env.user_with(10, 0);
    let kp = bob.kp.insecure_clone();
    let open = ix(
        multiverse::accounts::OpenLoan {
            market: market_pda(w.market),
            loan: loan_pda(w.market, 0, &bob.pk()),
            owner: bob.pk(),
            system_program: SYSTEM_PROGRAM,
        },
        multiverse::instruction::OpenLoan { tier: 0 },
    );
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 5_000_000_000);
    let post = ix(
        loan_accounts(&w, &bob, false),
        multiverse::instruction::DepositCollateral {
            piece: CollateralKey::Real(Asset::Sol),
            amount: 5 * SOL,
        },
    );
    w.env.ok(&[open, dep, post], &[&kp]);
    let pools = w.env.pool_keys(w.market);
    // 5 SOL at 150 with a 60% borrow line: 450 USDC; 500 is too much.
    let too_much = with_remaining(ix(loan_accounts(&w, &bob, false), multiverse::instruction::Borrow { amount: 500 * USDC }), &pools);
    w.env.fails(&[too_much], &[&kp], "Unhealthy");
    let borrow = with_remaining(ix(loan_accounts(&w, &bob, false), multiverse::instruction::Borrow { amount: 300 * USDC }), &pools);
    let out = w.env.withdraw_ix(&bob, Asset::Usdc, None);
    w.env.ok(&[borrow, out], &[&kp]);
    assert_eq!(w.env.token_balance(&bob.usdc_ata), 300_000_000);
    let m = w.env.market(w.market);
    assert_eq!(m.tiers[0].market.total_borrow_assets, 300 * USDC);
    assert_eq!(m.tiers[0].borrowers, 1);
    // Without pools the borrow cannot be priced.
    let blind = ix(loan_accounts(&w, &bob, false), multiverse::instruction::Borrow { amount: 10 * USDC });
    w.env.fails(&[blind], &[&kp], "UnknownPool");
    // A day later the debt has grown; repay it all from a fresh deposit.
    w.env.warp(86_400);
    let dep = w.env.deposit_ix(&bob, Asset::Usdc, 300_000_000);
    // Interest is owed on top: give bob 10 USDC more.
    let admin = w.env.admin.insecure_clone();
    let usdc_mint = w.env.usdc_mint;
    litesvm_token::MintTo::new(&mut w.env.svm, &admin, &usdc_mint, &bob.usdc_ata, 10_000_000).send().unwrap();
    let dep2 = w.env.deposit_ix(&bob, Asset::Usdc, 10_000_000);
    let repay = ix(
        multiverse::accounts::Repay {
            config: config_pda(),
            market: market_pda(w.market),
            user: user_pda(&bob.pk()),
            loan: loan_pda(w.market, 0, &bob.pk()),
            payer: bob.pk(),
        },
        multiverse::instruction::Repay { max_amount: u128::MAX },
    );
    w.env.ok(&[dep, dep2, repay], &[&kp]);
    let loan: Loan = w.env.get(&loan_pda(w.market, 0, &bob.pk()));
    assert_eq!(loan.borrow_shares, 0);
    let m = w.env.market(w.market);
    assert_eq!(m.tiers[0].borrowers, 0);
    assert!(m.tiers[0].market.total_supply_assets > 50_000 * USDC, "lenders earned interest");
    // Collateral back to the wallet.
    let take = ix(
        loan_accounts(&w, &bob, false),
        multiverse::instruction::WithdrawCollateral {
            piece: CollateralKey::Real(Asset::Sol),
            amount: 5 * SOL,
        },
    );
    let out = w.env.withdraw_ix(&bob, Asset::Sol, None);
    w.env.ok(&[take, out], &[&kp]);
    assert_eq!(w.env.token_balance(&bob.sol_ata), 10_000_000_000);
}

#[test]
fn order_book_fill_and_settle() {
    let mut w = world();
    let bob = w.env.user_with(10, 0);
    let carol = w.env.user_with(0, 10_000);
    for u in [&bob, &carol] {
        w.env.open_ledger(u, w.market);
    }
    let payer = w.env.admin.insecure_clone();
    let open = ix(
        multiverse::accounts::OpenBook {
            market: market_pda(w.market),
            book: book_pda(w.market, 0x2),
            payer: payer.pubkey(),
            system_program: SYSTEM_PROGRAM,
        },
        multiverse::instruction::OpenBook { mask: 0x2 },
    );
    w.env.ok(&[open], &[&payer]);
    let book_accounts = |u: &User| multiverse::accounts::BookAction {
        config: config_pda(),
        market: market_pda(w.market),
        book: book_pda(w.market, 0x2),
        user: user_pda(&u.pk()),
        ledger: ledger_pda(w.market, &u.pk()),
        owner: u.pk(),
    };
    // Bob asks 1 SOL-if-world-1 at 160, escrowed straight from real SOL.
    let expiry = w.env.now() + 3_600;
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 1_000_000_000);
    let post = ix(
        book_accounts(&bob),
        multiverse::instruction::PostOrder {
            side: Side::Ask,
            price: 160 * WAD,
            amount: SOL,
            expiry_sec: expiry,
            from_real: true,
        },
    );
    let bk = bob.kp.insecure_clone();
    w.env.ok(&[dep, post], &[&bk]);
    let book: Book = w.env.get(&book_pda(w.market, 0x2));
    assert_eq!(book.orders.len(), 1);
    let id = book.orders[0].id;
    assert_eq!(order_location(id), (w.market, 0x2));
    // The rest of the split stayed with bob: SOL-if-{0,2,3}.
    let l = w.env.ledger(w.market, &bob.pk());
    assert_eq!(l.balance(Asset::Sol, 0x1), SOL);
    assert_eq!(l.balance(Asset::Sol, 0x2), 0);
    // Carol buys it with USDC-if-world-1 through the router.
    let ck = carol.kp.insecure_clone();
    let dep = w.env.deposit_ix(&carol, Asset::Usdc, 160_000_000);
    let buy = ix(
        router_accounts(&w.env, &carol, w.market, None),
        multiverse::instruction::ConditionalTrade {
            buy: true,
            amount: 160 * USDC,
            mask: 0x2,
            plans: vec![vec![], vec![PlanFill { order_id: id, amount: SOL }], vec![], vec![]],
            min_out: vec![0, SOL, 0, 0],
            to_lending: false,
            borrow: 0,
        },
    );
    let buy = with_remaining(buy, &[book_pda(w.market, 0x2)]);
    w.env.ok(&[dep, buy], &[&ck]);
    assert_eq!(w.env.ledger(w.market, &carol.pk()).balance(Asset::Sol, 0x2), SOL);
    // Bob settles and holds the USDC-if-world-1.
    let settle = ix(book_accounts(&bob), multiverse::instruction::SettleOrders {});
    w.env.ok(&[settle], &[&bk]);
    assert_eq!(w.env.ledger(w.market, &bob.pk()).balance(Asset::Usdc, 0x2), 160 * USDC);
    let book: Book = w.env.get(&book_pda(w.market, 0x2));
    assert!(book.orders.is_empty());
    assert_eq!(w.env.user(&bob.pk()).open_orders, 0);
    w.env.check_backing(w.market);
}

#[test]
fn root_lp_deposit_and_withdraw() {
    let mut w = world();
    let dan = w.env.user_with(20, 5_000);
    w.env.open_ledger(&dan, w.market);
    let dk = dan.kp.insecure_clone();
    let open = ix(
        multiverse::accounts::OpenRootShare {
            market: market_pda(w.market),
            share: root_pda(w.market, &dan.pk()),
            owner: dan.pk(),
            system_program: SYSTEM_PROGRAM,
        },
        multiverse::instruction::OpenRootShare {},
    );
    let lp = |w: &World| multiverse::accounts::RootLp {
        config: config_pda(),
        market: market_pda(w.market),
        user: user_pda(&dan.pk()),
        ledger: ledger_pda(w.market, &dan.pk()),
        share: root_pda(w.market, &dan.pk()),
        owner: dan.pk(),
    };
    let world_pools: Vec<Pubkey> = (1..=4).map(pool_pda).collect();
    let d1 = w.env.deposit_ix(&dan, Asset::Sol, 10_000_000_000);
    let d2 = w.env.deposit_ix(&dan, Asset::Usdc, 2_000_000_000);
    let dep = with_remaining(
        ix(lp(&w), multiverse::instruction::RootDeposit { sol: 10 * SOL, usdc: 2_000 * USDC, min_shares: 1 }),
        &world_pools,
    );
    w.env.ok(&[open, d1, d2, dep], &[&dk]);
    let share: RootShare = w.env.get(&root_pda(w.market, &dan.pk()));
    assert!(share.shares > 0);
    let m = w.env.market(w.market);
    assert_eq!(m.root_lp.supply, share.shares + multiverse::logic::rootlp::MINIMUM_SHARES);
    assert!(w.env.pool(1).root_position.liquidity > 0);
    w.env.check_backing(w.market);
    // Withdraw everything: about what went in comes back as real tokens.
    let out = with_remaining(
        ix(lp(&w), multiverse::instruction::RootWithdraw { shares: share.shares, min_sol_out: vec![0; 4], min_usdc_out: vec![0; 4] }),
        &world_pools,
    );
    let o1 = w.env.withdraw_ix(&dan, Asset::Sol, None);
    let o2 = w.env.withdraw_ix(&dan, Asset::Usdc, None);
    w.env.ok(&[out, o1, o2], &[&dk]);
    let sol = w.env.token_balance(&dan.sol_ata);
    let usdc = w.env.token_balance(&dan.usdc_ata);
    assert!(sol >= 19_999_000_000, "sol {sol}");
    assert!(usdc >= 4_999_000_000, "usdc {usdc}");
    w.env.check_backing(w.market);
}

fn event_ix(w: &World, event: u64, caller: Pubkey, data: impl anchor_lang::InstructionData) -> anchor_lang::solana_program::instruction::Instruction {
    let i = ix(
        multiverse::accounts::EventAction {
            config: config_pda(),
            event: event_pda(event),
            caller,
        },
        data,
    );
    with_remaining(i, &[market_pda(w.market)])
}

#[test]
fn report_halt_dispute_finalize_redeem() {
    let mut w = world();
    let admin = w.env.admin.insecure_clone();
    let set = ix(
        multiverse::accounts::OwnerOnly { config: config_pda(), owner: admin.pubkey() },
        multiverse::instruction::SetReporter { reporter: Some(admin.pubkey()) },
    );
    w.env.ok(&[set], &[&admin]);
    let bob = w.env.user_with(10, 0);
    w.env.open_ledger(&bob, w.market);
    let bk = bob.kp.insecure_clone();
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 4_000_000_000);
    let split = w.env.split_ix(&bob, w.market, Asset::Sol, 0xF, &[1, 2, 4, 8], 4 * SOL);
    w.env.ok(&[dep, split], &[&bk]);

    let [e1, e2] = w.events;
    // Without the market the report is refused.
    let lonely = ix(
        multiverse::accounts::EventAction { config: config_pda(), event: event_pda(e1), caller: admin.pubkey() },
        multiverse::instruction::ReportOutcome { outcome: 0, evidence: "x".into() },
    );
    w.env.fails(&[lonely], &[&admin], "MarketsMissing");
    let report = event_ix(&w, e1, admin.pubkey(), multiverse::instruction::ReportOutcome { outcome: 0, evidence: "source says no".into() });
    w.env.ok(&[report], &[&admin]);
    assert_eq!(w.env.market(w.market).halted_events, 0b01);
    let pool = w.env.pool(1);
    let swap = w.env.swap_ix(&bob, &pool, true, SOL / 10, 0);
    w.env.fails(&[swap], &[&bk], "ScenarioHalted");
    // Disputed: trading resumes.
    let dispute = event_ix(&w, e1, admin.pubkey(), multiverse::instruction::Dispute {});
    w.env.ok(&[dispute], &[&admin]);
    assert_eq!(w.env.market(w.market).halted_events, 0);
    // Reported again, finalized after the window: e1 = No leaves worlds 0 and 2.
    let report = event_ix(&w, e1, admin.pubkey(), multiverse::instruction::ReportOutcome { outcome: 0, evidence: "again".into() });
    w.env.ok(&[report], &[&admin]);
    let early = event_ix(&w, e1, bob.pk(), multiverse::instruction::Finalize {});
    w.env.fails(&[early], &[&bk], "DisputeWindowNotOver");
    w.env.warp(3_601);
    let fin = event_ix(&w, e1, bob.pk(), multiverse::instruction::Finalize {});
    w.env.ok(&[fin], &[&bk]);
    let m = w.env.market(w.market);
    assert_eq!(m.possible, 0b0101);
    assert_eq!(m.resolution_count, 1);
    w.env.check_backing(w.market);
    // The owner resolves e2 = Yes at once: only world 2 (e1 No, e2 Yes) is left.
    let resolve = event_ix(&w, e2, admin.pubkey(), multiverse::instruction::AdminResolve { outcome: 1 });
    w.env.ok(&[resolve], &[&admin]);
    assert_eq!(w.env.market(w.market).possible, 0b0100);
    // SOL-if-world-2 redeems 1:1 and goes back to the wallet; the dead worlds' tokens do not.
    let redeem = ix(
        w.env.verse_accounts(&bob, w.market),
        multiverse::instruction::Redeem { asset: Asset::Sol, mask: 0x4, amount: SOL },
    );
    let out = w.env.withdraw_ix(&bob, Asset::Sol, None);
    w.env.ok(&[redeem, out], &[&bk]);
    assert_eq!(w.env.token_balance(&bob.sol_ata), 7_000_000_000);
    let dead = ix(
        w.env.verse_accounts(&bob, w.market),
        multiverse::instruction::Redeem { asset: Asset::Sol, mask: 0x1, amount: SOL },
    );
    w.env.fails(&[dead], &[&bk], "NotCollapsed");
    w.env.check_backing(w.market);
}

#[test]
fn pause_blocks_and_guardian_limits() {
    let mut w = world();
    let admin = w.env.admin.insecure_clone();
    let guardian = w.env.user_with(0, 0);
    let set = ix(
        multiverse::accounts::OwnerOnly { config: config_pda(), owner: admin.pubkey() },
        multiverse::instruction::SetGuardian { guardian: Some(guardian.pk()) },
    );
    w.env.ok(&[set], &[&admin]);
    let gk = guardian.kp.insecure_clone();
    let pause = |flags: u32, by: Pubkey| {
        ix(
            multiverse::accounts::Pause { config: config_pda(), caller: by },
            multiverse::instruction::Pause { flags, reason: "test".into() },
        )
    };
    w.env.fails(&[pause(PauseFlag::Exit.bit(), gk.pubkey())], &[&gk], "GuardianCannotPauseExit");
    w.env.ok(&[pause(PauseFlag::Mint.bit(), gk.pubkey())], &[&gk]);
    let split = w.env.split_ix(&w.admin, w.market, Asset::Sol, 0xF, &[0x3, 0xC], SOL);
    w.env.fails(&[split], &[&admin], "Paused(mint)");
    let unpause = ix(
        multiverse::accounts::OwnerOnly { config: config_pda(), owner: admin.pubkey() },
        multiverse::instruction::Unpause { flags: PauseFlag::Mint.bit(), liquidation_grace_sec: None },
    );
    w.env.ok(&[unpause], &[&admin]);
    let split = w.env.split_ix(&w.admin, w.market, Asset::Sol, 0xF, &[0x3, 0xC], SOL);
    w.env.ok(&[split], &[&admin]);
    let _ = Receive::Tokens;
}

fn open_loan_ix(w: &World, u: &User) -> anchor_lang::solana_program::instruction::Instruction {
    ix(
        multiverse::accounts::OpenLoan {
            market: market_pda(w.market),
            loan: loan_pda(w.market, 0, &u.pk()),
            owner: u.pk(),
            system_program: SYSTEM_PROGRAM,
        },
        multiverse::instruction::OpenLoan { tier: 0 },
    )
}

#[test]
fn liquidation_after_world_prices_fall() {
    let mut w = world();
    let carol = lending_ready(&mut w);
    let bob = w.env.user_with(10, 0);
    let kp = bob.kp.insecure_clone();
    let pools = w.env.pool_keys(w.market);
    let dep = w.env.deposit_ix(&bob, Asset::Sol, 5_000_000_000);
    let post = ix(
        loan_accounts(&w, &bob, false),
        multiverse::instruction::DepositCollateral { piece: CollateralKey::Real(Asset::Sol), amount: 5 * SOL },
    );
    let borrow = with_remaining(ix(loan_accounts(&w, &bob, false), multiverse::instruction::Borrow { amount: 440 * USDC }), &pools);
    let meta = w.env.ok(&[open_loan_ix(&w, &bob), dep, post, borrow], &[&kp]);
    println!("borrow with 7 pools: {} CU", meta.compute_units_consumed);

    let liq = |w: &World, repay: Option<u128>| {
        with_remaining(
            ix(
                multiverse::accounts::Liquidate {
                    config: config_pda(),
                    market: market_pda(w.market),
                    loan: loan_pda(w.market, 0, &bob.pk()),
                    user: user_pda(&carol.pk()),
                    ledger: ledger_pda(w.market, &carol.pk()),
                    liquidator: carol.pk(),
                },
                multiverse::instruction::Liquidate { repay, budget: 1_000 * USDC, receive: Receive::Tokens, min_out: None },
            ),
            &w.env.pool_keys(w.market),
        )
    };
    w.env.open_ledger(&carol, w.market);
    let ck = carol.kp.insecure_clone();
    let dep = w.env.deposit_ix(&carol, Asset::Usdc, 1_000_000_000);
    w.env.ok(&[dep], &[&ck]);
    w.env.fails(&[liq(&w, None)], &[&ck], "NotLiquidatable");

    // The admin sells 150 SOL into every world pool; a window later the TWAP has followed.
    let admin = w.admin.kp.insecure_clone();
    let sells: Vec<_> = (1..=4).map(|id| {
        let p = w.env.pool(id);
        w.env.swap_ix(&w.admin, &p, true, 150 * SOL, 0)
    }).collect();
    w.env.ok(&sells, &[&admin]);
    w.env.warp(1_900);
    let meta = w.env.ok(&[liq(&w, None)], &[&ck]);
    println!("liquidate with 7 pools: {} CU", meta.compute_units_consumed);
    let loan: Loan = w.env.get(&loan_pda(w.market, 0, &bob.pk()));
    let left = loan.pieces.iter().find(|p| p.key == CollateralKey::Real(Asset::Sol)).map_or(0, |p| p.amount);
    assert!(left < 5 * SOL, "collateral seized");
    let seized = w.env.user(&carol.pk()).real[Asset::Sol.index()];
    assert_eq!(seized + left, 5 * SOL);
    let m = w.env.market(w.market);
    assert!(m.tiers[0].market.total_borrow_assets < 440 * USDC);
    w.env.check_backing(w.market);
}

#[test]
fn eight_worlds_fit_one_transaction() {
    let mut env = Env::new();
    let admin = env.admin_user(10_000, 10_000_000);
    env.deposit(&admin, 2_000, 2_000_000);
    let events: Vec<u64> = (0..3).map(|i| env.create_event(&format!("Event {i}?"))).collect();
    let market = env.create_market(&events);
    env.open_ledger(&admin, market);
    let singles: Vec<u8> = (0..8).map(|w| 1u8 << w).collect();
    env.split(&admin, market, Asset::Sol, 0xFF, &singles, 800 * SOL);
    env.split(&admin, market, Asset::Usdc, 0xFF, &singles, 400_000 * USDC);
    env.split(&admin, market, Asset::Usdc, 0xFF, &[0x0F, 0xF0], 20_000 * USDC);
    env.split(&admin, market, Asset::Usdc, 0xFF, &[0x03, 0x0C, 0x30, 0xC0], 20_000 * USDC);
    for w in 0..8u8 {
        env.create_pool(market, PoolKind::Within { world: w }, 50 * SOL, 7_500 * USDC);
    }
    for (a, b) in [(0x0F, 0xF0), (0x03, 0x0C), (0x30, 0xC0), (0x01, 0x02), (0x04, 0x08), (0x10, 0x20), (0x40, 0x80)] {
        env.create_pool(market, PoolKind::Between { mask0: a, mask1: b }, 10_000 * USDC, 10_000 * USDC);
    }
    assert_eq!(env.market(market).pool_ids.len(), 15);
    env.check_backing(market);
    // A conditional buy across all eight worlds with lending, then a borrow with every pool loaded.
    let bob = env.user_with(0, 10_000);
    env.open_ledger(&bob, market);
    let kp = bob.kp.insecure_clone();
    let open = ix(
        multiverse::accounts::OpenLoan { market: market_pda(market), loan: loan_pda(market, 0, &bob.pk()), owner: bob.pk(), system_program: SYSTEM_PROGRAM },
        multiverse::instruction::OpenLoan { tier: 0 },
    );
    env.ok(&[open], &[&kp]);
    let dep = env.deposit_ix(&bob, Asset::Usdc, 1_000_000_000);
    let buy = ix(
        multiverse::accounts::RouterAction {
            config: config_pda(),
            market: market_pda(market),
            user: user_pda(&bob.pk()),
            ledger: ledger_pda(market, &bob.pk()),
            loan: Some(loan_pda(market, 0, &bob.pk())),
            owner: bob.pk(),
        },
        multiverse::instruction::ConditionalTrade {
            buy: true,
            amount: 1_000 * USDC,
            mask: 0xFF,
            plans: vec![vec![]; 8],
            min_out: vec![0; 8],
            to_lending: true,
            borrow: 0,
        },
    );
    let buy = with_remaining(buy, &env.pool_keys(market));
    let meta = env.ok(&[dep, buy], &[&kp]);
    println!("8-world conditional buy into lending: {} CU", meta.compute_units_consumed);
    let loan: Loan = env.get(&loan_pda(market, 0, &bob.pk()));
    assert_eq!(loan.pieces.len(), 8);
    // Lend, age the prices, borrow with all 15 pools.
    let admin_kp = env.admin.insecure_clone();
    let cfg = MarketPriceCfg { min_age_sec: 60, min_depth: WAD, reference: false, max_deviation: WAD / 10, max_haircut: WAD / 5 };
    let i = ix(
        multiverse::accounts::OwnerMarket { config: config_pda(), market: market_pda(market), owner: admin_kp.pubkey() },
        multiverse::instruction::SetMarketPriceConfig { cfg },
    );
    env.ok(&[i], &[&admin_kp]);
    let open = ix(
        multiverse::accounts::OpenDeposit { market: market_pda(market), deposit: deposit_pda(market, 0, &admin.pk()), owner: admin.pk(), system_program: SYSTEM_PROGRAM },
        multiverse::instruction::OpenDeposit { tier: 0 },
    );
    let supply = ix(
        multiverse::accounts::SupplyAction { config: config_pda(), market: market_pda(market), user: user_pda(&admin.pk()), deposit: deposit_pda(market, 0, &admin.pk()), owner: admin.pk() },
        multiverse::instruction::Supply { amount: 100_000 * USDC },
    );
    env.ok(&[open, supply], &[&admin_kp]);
    env.warp(120);
    let borrow = with_remaining(
        ix(
            multiverse::accounts::LoanAction { config: config_pda(), market: market_pda(market), user: user_pda(&bob.pk()), ledger: None, loan: loan_pda(market, 0, &bob.pk()), owner: bob.pk() },
            multiverse::instruction::Borrow { amount: 200 * USDC },
        ),
        &env.pool_keys(market),
    );
    let meta = env.ok(&[borrow], &[&kp]);
    println!("8-world borrow with 15 pools: {} CU", meta.compute_units_consumed);
    assert!(meta.compute_units_consumed < 1_400_000);
    env.check_backing(market);
}
