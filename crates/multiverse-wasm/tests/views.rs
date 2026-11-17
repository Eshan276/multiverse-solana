//! The engine over accounts made by the real program in LiteSVM: every view the app reads, checked against what
//! the program stored.

#[path = "../../../programs/multiverse/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;

use anchor_lang::prelude::Pubkey;
use common::*;
use multiverse::logic::router::PlanFill;
use multiverse::state::*;
use multiverse_wasm::Engine;
use serde_json::{json, Value};
use solana_signer::Signer;

const SOL: u128 = common::WAD;
const USDC: u128 = common::WAD;

struct World {
    env: Env,
    admin: User,
    market: u64,
    users: Vec<Pubkey>,
}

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
    let users = vec![admin.pk()];
    World {
        env,
        admin,
        market,
        users,
    }
}

/// What `getProgramAccounts` would return: every account at the program's PDAs for the known users.
fn engine(w: &World) -> Engine {
    let c = w.env.config();
    let mut keys = vec![config_pda()];
    keys.extend((1..=c.event_count).map(event_pda));
    keys.extend((1..=c.market_count).map(market_pda));
    keys.extend((1..=c.pool_count).map(pool_pda));
    for u in &w.users {
        keys.push(user_pda(u));
        for m in 1..=c.market_count {
            keys.push(ledger_pda(m, u));
            keys.push(root_pda(m, u));
            for t in 0..3 {
                keys.push(loan_pda(m, t, u));
                keys.push(deposit_pda(m, t, u));
            }
        }
        keys.extend((1..=c.pool_count).map(|p| position_pda(p, u)));
    }
    for m in 1..=c.market_count {
        keys.extend((1..16u8).map(|k| book_pda(m, k)));
    }
    let mut e = Engine::new();
    e.set_now(w.env.now());
    let mut n = 0;
    for k in keys {
        if let Some(a) = w.env.svm.get_account(&k) {
            assert_eq!(a.owner, multiverse::ID);
            assert!(e.add_account(&a.data), "unrecognised account {k}");
            n += 1;
        }
    }
    assert!(n > 8);
    e
}

fn view(e: &Engine, method: &str, args: Value) -> Value {
    let out = e.view_json(method, &args.to_string()).unwrap_or_else(|err| panic!("{method}: {err}"));
    serde_json::from_str(&out).unwrap()
}

fn big(v: &Value) -> u128 {
    v.as_str().unwrap_or_else(|| panic!("not a string: {v}")).parse().unwrap()
}

#[test]
fn scenario_views_match_the_program() {
    let w = world();
    let e = engine(&w);
    let admin = w.admin.pk().to_string();
    let t = view(&e, "trade_view", json!({ "scenario_id": w.market, "account_id": admin }));
    let s = &t["scenario"];
    assert_eq!(s["world_count"], 4);
    assert_eq!(s["possible"], 15);
    assert_eq!(s["odds_known"], true);
    let worlds = s["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), 4);
    for (i, x) in worlds.iter().enumerate() {
        assert_eq!(big(&x["sol_price"]), 150 * common::WAD);
        assert_eq!(x["backed"], true);
        assert_eq!(x["pool_initialized"], true);
        assert_eq!(big(&x["odds"]), common::WAD / 4, "world {i}");
        assert_eq!(big(&x["user_sol"]), 600 * SOL);
        assert_eq!(x["sol_token_id"], format!("{}:sol:{}", w.market, 1 << i));
    }
    assert_eq!(worlds[0]["label"], "No·No");
    assert_eq!(worlds[3]["label"], "Yes·Yes");
    assert_eq!(big(&s["implied_spot"]), 150 * common::WAD);
    assert_eq!(t["events"].as_array().unwrap().len(), 2);
    assert_eq!(t["events"][0]["question"], "Will A happen?");
    assert_eq!(t["now_sec"], w.env.now());
    // The impact meter is rebuilt from the TWAP rings: every point prices all four worlds at 150.
    let impact = t["impact"].as_array().unwrap();
    assert!(!impact.is_empty());
    let last = impact.last().unwrap()["prices"].as_array().unwrap();
    assert_eq!(last.len(), 4);
    for p in last {
        let p = big(p);
        assert!(p.abs_diff(150 * common::WAD) < common::WAD / 10, "{p}");
    }

    let ws = view(&e, "world_supply", json!({ "scenario_id": w.market }));
    assert_eq!(big(&ws["sol_reserves"]), 1_000 * SOL);
    assert!(ws["sol"].as_array().unwrap().iter().all(|x| big(x) == 1_000 * SOL));

    let info = view(&e, "get_scenario", json!({ "scenario_id": w.market }));
    assert_eq!(info["root"], 15);
    assert_eq!(info["pool_ids"].as_array().unwrap().len(), 7);
    assert_eq!(view(&e, "is_halted", json!({ "scenario_id": w.market })), false);
    assert_eq!(view(&e, "scenario_count", json!({})), 1);
    assert_eq!(view(&e, "verse_label", json!({ "scenario_id": w.market, "mask": 15 })), "ANY");
    assert_eq!(view(&e, "markets_of", json!({ "account_id": admin })), json!([w.market]));
    let err = e.view_json("trade_view", r#"{"scenario_id":9}"#).unwrap_err();
    assert_eq!(err, "UnknownScenario(9)");
    assert!(e.view_json("no_such_view", "{}").unwrap_err().starts_with("MethodNotFound"));
}

#[test]
fn pools_quotes_and_cards() {
    let w = world();
    let e = engine(&w);
    let p = view(&e, "get_pool", json!({ "pool_id": 1 }));
    assert_eq!(p["kind"], "within");
    assert_eq!(p["world"], 0);
    assert_eq!(big(&p["sol_reserve"]), 400 * SOL);
    assert_eq!(big(&p["reserve1"]), 60_000 * USDC);
    assert_eq!(p["token0"], format!("{}:sol:1", w.market));
    assert_eq!(p["fee_pips"], 3000);
    let between = view(&e, "get_pool", json!({ "pool_id": 5 }));
    assert_eq!(between["kind"], "between");
    assert_eq!(between["sol_reserve"], Value::Null);
    assert_eq!(view(&e, "get_pool", json!({ "pool_id": 99 })), Value::Null);

    // Selling 1 SOL into world 0 against 400 SOL / 60k USDC: just under 150 less the fee.
    let q = view(&e, "quote_sell", json!({ "scenario_id": w.market, "sol_amount": SOL.to_string(), "sell_mask": 1 }));
    let q = q.as_array().unwrap();
    assert_eq!(q.len(), 4);
    let out = big(&q[0]);
    assert!(out > 148 * USDC && out < 150 * USDC, "{out}");
    assert_eq!(big(&q[1]), 0);
    let parts = view(
        &e,
        "quote_sell_parts",
        json!({ "scenario_id": w.market, "parts": [{ "world": 0, "sol_amount": SOL.to_string() }, { "world": 7, "sol_amount": "1" }] }),
    );
    assert_eq!(big(&parts[0]), out);
    assert_eq!(big(&parts[1]), 0);

    let list = view(&e, "list_markets", json!({ "listed_only": false }));
    let cards = list["markets"].as_array().unwrap();
    assert_eq!(cards.len(), 1);
    let card = &cards[0];
    assert_eq!(card["scenario_id"], w.market);
    assert_eq!(card["status"], "open");
    assert_eq!(card["pool_count"], 7);
    assert_eq!(card["odds_known"], true);
    assert_eq!(big(&card["min_world_depth"]), 60_000 * USDC);
    assert_eq!(list["next_from"], Value::Null);
    assert_eq!(view(&e, "market_cards", json!({ "scenario_ids": [w.market] }))[0], *card);
    assert_eq!(view(&e, "get_market", json!({ "scenario_id": w.market })), *card);
    let meta = view(&e, "event_meta", json!({ "event_id": 1 }));
    assert_eq!(meta["event_id"], 1);
    assert_eq!(view(&e, "get_events", json!({ "event_ids": [1, 2] })).as_array().unwrap().len(), 2);

    let cfg = view(&e, "get_app_config", json!({}));
    assert_eq!(cfg["owner_id"], w.admin.pk().to_string());
    assert_eq!(cfg["sol"]["decimals"], SOL_DECIMALS);
    assert_eq!(cfg["usdc"]["mint"], w.env.usdc_mint.to_string());
    assert_eq!(cfg["scenario_count"], 1);
    assert_eq!(cfg["paused"], json!([]));
    assert_eq!(cfg["lending"]["defaults"].as_array().unwrap().len(), 3);
    assert_eq!(view(&e, "pause_state", json!({}))["paused"], json!([]));
    assert!(view(&e, "market_params", json!({}))["params"]["bond_market"].is_string());
    assert_eq!(view(&e, "list_proposals", json!({}))["proposals"], json!([]));
}

#[test]
fn balances_orders_and_lending() {
    let mut w = world();
    let admin = w.env.admin.insecure_clone();
    // Trusted prices after a minute.
    let cfg = MarketPriceCfg {
        min_age_sec: 60,
        min_depth: common::WAD,
        reference: false,
        max_deviation: common::WAD / 10,
        max_haircut: common::WAD / 5,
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
    w.env.warp(120);

    // Bob borrows 300 USDC against 5 real SOL.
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
    let loan_accounts = || multiverse::accounts::LoanAction {
        config: config_pda(),
        market: market_pda(w.market),
        user: user_pda(&bob.pk()),
        ledger: None,
        loan: loan_pda(w.market, 0, &bob.pk()),
        owner: bob.pk(),
    };
    let post = ix(
        loan_accounts(),
        multiverse::instruction::DepositCollateral {
            piece: CollateralKey::Real(Asset::Sol),
            amount: 5 * SOL,
        },
    );
    let pools = w.env.pool_keys(w.market);
    let borrow = with_remaining(ix(loan_accounts(), multiverse::instruction::Borrow { amount: 300 * USDC }), &pools);
    w.env.ok(&[open, dep, post, borrow], &[&kp]);

    // The admin asks 1 SOL-if-world-1 at 160 on the book.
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
    let post = ix(
        multiverse::accounts::BookAction {
            config: config_pda(),
            market: market_pda(w.market),
            book: book_pda(w.market, 0x2),
            user: user_pda(&w.admin.pk()),
            ledger: ledger_pda(w.market, &w.admin.pk()),
            owner: w.admin.pk(),
        },
        multiverse::instruction::PostOrder {
            side: Side::Ask,
            price: 160 * common::WAD,
            amount: SOL,
            expiry_sec: w.env.now() + 3_600,
            from_real: false,
        },
    );
    let ak = w.admin.kp.insecure_clone();
    w.env.ok(&[open, post], &[&ak]);
    let book: Book = w.env.get(&book_pda(w.market, 0x2));
    let ask_id = book.orders[0].id;
    // Carol buys half of it with USDC-if-world-1 through the router; the admin has not settled yet.
    w.env.open_ledger(&carol, w.market);
    let dep = w.env.deposit_ix(&carol, Asset::Usdc, 80_000_000);
    let buy = ix(
        multiverse::accounts::RouterAction {
            config: config_pda(),
            market: market_pda(w.market),
            user: user_pda(&carol.pk()),
            ledger: ledger_pda(w.market, &carol.pk()),
            loan: None,
            owner: carol.pk(),
        },
        multiverse::instruction::ConditionalTrade {
            buy: true,
            amount: 80 * USDC,
            mask: 0x2,
            plans: vec![vec![], vec![PlanFill { order_id: ask_id, amount: SOL / 2 }], vec![], vec![]],
            min_out: vec![0, SOL / 2, 0, 0],
            to_lending: false,
            borrow: 0,
        },
    );
    let buy = with_remaining(buy, &[book_pda(w.market, 0x2)]);
    w.env.ok(&[dep, buy], &[&ck]);

    w.users.push(carol.pk());
    w.users.push(bob.pk());
    let e = engine(&w);
    let (bob_id, carol_id, admin_id) = (bob.pk().to_string(), carol.pk().to_string(), w.admin.pk().to_string());

    let b = view(&e, "borrow_view", json!({ "scenario_id": w.market, "account_id": bob_id }));
    let a = &b["account"];
    assert_eq!(big(&a["debt"]), 300 * USDC);
    assert!(a["health_factor"].is_string());
    assert_eq!(a["liquidation"], "none");
    assert_eq!(a["tier"], "normal");
    assert_eq!(a["collateral"][0]["is_real"], true);
    assert_eq!(a["collateral"][0]["asset"], "sol");
    assert_eq!(big(&a["collateral"][0]["amount"]), 5 * SOL);
    assert_eq!(a["world_price_ok"], json!([true, true, true, true]));
    // 5 SOL at 150 with a 60% line is 450; 300 used.
    let max = big(&a["max_borrow"]);
    assert!(max > 140 * USDC && max <= 150 * USDC, "{max}");
    assert_eq!(view(&e, "debt_of", json!({ "scenario_id": w.market, "account_id": bob_id })), json!((300 * USDC).to_string()));

    let l = view(&e, "lend_view", json!({ "scenario_id": w.market, "account_id": carol_id }));
    assert_eq!(big(&l["account"]["supplied"]), 50_000 * USDC);
    assert_eq!(big(&l["account"]["market_borrow"]), 300 * USDC);
    assert_eq!(l["worlds"].as_array().unwrap().len(), 4);
    let tiers = view(&e, "lending_tiers", json!({ "scenario_id": w.market }));
    assert_eq!(tiers.as_array().unwrap().len(), 3);
    // NEAR's order: safe, normal, bold.
    assert_eq!(tiers[0]["tier"], "safe");
    assert_eq!(tiers[1]["tier"], "normal");
    assert_eq!(tiers[1]["market"]["borrowers"], 1);
    assert_eq!(tiers[0]["market"]["borrowers"], 0);

    let page = view(&e, "borrowers", json!({ "scenario_id": w.market }));
    assert_eq!(page["total"], 1);
    assert_eq!(page["rows"][0]["account_id"], bob_id);
    assert_eq!(big(&page["rows"][0]["debt"]), 300 * USDC);
    let healthy = view(&e, "borrowers", json!({ "scenario_id": w.market, "max_health_factor": common::WAD.to_string() }));
    assert_eq!(healthy["rows"], json!([]));

    // A healthy loan: the quote says why nothing can be seized, with the debt and the posted piece.
    let q = view(&e, "liquidation_quote", json!({ "scenario_id": w.market, "account_id": bob_id, "repay_amount": "max" }));
    assert!(q["error"].as_str().unwrap().starts_with("NotLiquidatable"), "{q}");
    assert_eq!(big(&q["debt"]), 300 * USDC);
    assert_eq!(q["pieces"][0]["piece"], "sol");
    assert_eq!(view(&e, "get_event", json!({ "event_id": 1 }))["market_ids"], json!([w.market]));

    // The fill owes the admin 80 USDC-if-world-1: the balances count it and owed_orders names the book to settle.
    let owed = view(&e, "owed_orders", json!({ "account_id": admin_id, "scenario_id": w.market }));
    assert_eq!(owed, json!([{ "scenario_id": w.market, "mask": 2, "sol": "0", "usdc": (80 * USDC).to_string() }]));
    let held = w.env.ledger(w.market, &w.admin.pk()).balance(Asset::Usdc, 0x2);
    let token = format!("{}:usdc:2", w.market);
    let bal = view(&e, "mt_batch_balance_of", json!({ "account_id": admin_id, "token_ids": [token] }));
    assert_eq!(big(&bal[0]), held + 80 * USDC);
    assert_eq!(view(&e, "owed_orders", json!({ "account_id": carol_id })), json!([]));

    let pc = view(&e, "price_check", json!({ "scenario_id": w.market }));
    assert_eq!(pc["borrow_block"], Value::Null);
    assert_eq!(pc["reference"], Value::Null);

    // Real balances: bob's USDC was borrowed into his internal balance.
    assert_eq!(view(&e, "real_balance_of", json!({ "account_id": bob_id, "asset": "usdc" })), json!((300 * USDC).to_string()));
    let bals = view(
        &e,
        "mt_batch_balance_of",
        json!({ "account_id": admin_id, "token_ids": [format!("{}:sol:1", w.market), format!("{}:sol:2", w.market), "junk"] }),
    );
    assert_eq!(bals, json!([(600 * SOL).to_string(), (599 * SOL).to_string(), "0"]));
    let toks = view(&e, "mt_tokens_for_owner", json!({ "account_id": admin_id }));
    assert!(toks.as_array().unwrap().iter().any(|t| t["token_id"] == format!("{}:usdc:3", w.market)));
    assert!(view(&e, "storage_balance_of", json!({ "account_id": bob_id })).is_object());
    assert_eq!(view(&e, "storage_balance_of", json!({ "account_id": Pubkey::new_unique().to_string() })), Value::Null);

    // The order shows on the trade screen and in the maker's list.
    let t = view(&e, "trade_view", json!({ "scenario_id": w.market }));
    let orders = t["orders"].as_array().unwrap();
    assert_eq!(orders.len(), 1);
    assert_eq!(orders[0]["side"], "ask");
    assert_eq!(orders[0]["mask"], 2);
    assert_eq!(orders[0]["maker"], admin_id);
    assert_eq!(big(&orders[0]["price"]), 160 * common::WAD);
    let mine = view(&e, "orders_by_maker", json!({ "account_id": admin_id, "scenario_id": w.market }));
    assert_eq!(mine.as_array().unwrap().len(), 1);
    let book = view(&e, "orders_for_world", json!({ "scenario_id": w.market, "world": 1 }));
    assert_eq!(book["asks"].as_array().unwrap().len(), 1);
    assert_eq!(book["bids"], json!([]));
}
