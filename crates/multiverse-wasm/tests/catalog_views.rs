//! The catalogue's views over accounts the real program wrote: a combination's checks, its proposal while pledging,
//! the opening preview, and after the crank the pledge, the seed vault and the withdrawal preview.

#[path = "../../../programs/multiverse/tests/common/mod.rs"]
#[allow(dead_code)]
mod common;

use anchor_lang::prelude::Pubkey;
use common::catalog::*;
use common::*;
use multiverse::state::*;
use multiverse_wasm::Engine;
use serde_json::{json, Value};

const SOL: u128 = common::WAD;
const USDC: u128 = common::WAD;

fn engine(env: &Env, users: &[Pubkey]) -> Engine {
    let c = env.config();
    let mut keys = vec![config_pda()];
    keys.extend((1..=c.event_count).map(event_pda));
    keys.extend((1..=c.market_count).map(market_pda));
    keys.extend((1..=c.pool_count).map(pool_pda));
    keys.extend((1..=c.proposal_count).map(proposal_pda));
    for u in users {
        keys.push(user_pda(u));
        keys.extend((1..=c.proposal_count).map(|p| pledge_pda(p, u)));
        keys.extend((1..=c.market_count).map(|m| ledger_pda(m, u)));
    }
    let mut e = Engine::new();
    e.set_now(env.now());
    for k in keys {
        if let Some(a) = env.svm.get_account(&k) {
            if a.owner == multiverse::ID && !a.data.is_empty() {
                assert!(e.add_account(&a.data), "unrecognised account {k}");
            }
        }
    }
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
fn a_proposal_from_check_to_seed_withdrawal() {
    let mut d = demo();
    let [e1, e2, e3] = d.events;
    let carol = d.env.user_with(5_000, 2_000_000);
    d.env.deposit(&carol, 3_000, 1_000_000);
    let users = [carol.pk()];

    // the check before proposing matches what the program then stores
    let e = engine(&d.env, &users);
    let check = view(&e, "market_check", json!({ "event_ids": [e3, e1] }));
    assert_eq!(check["blocker"], Value::Null, "{check}");
    assert_eq!(check["canonical"], json!([e1, e3]));
    assert_eq!(check["world_count"], 4);
    let taken = view(&e, "market_check", json!({ "event_ids": [e1, e2] }));
    assert_eq!(taken["blocker"], json!(format!("MarketExists({})", d.anchor)));
    assert_eq!(taken["listed_market"], json!(d.anchor));
    let pricing = view(&e, "pricing_markets", json!({ "event_ids": [e1, e3] }));
    let ids: Vec<u64> = pricing.as_array().unwrap().iter().map(|m| m["scenario_id"].as_u64().unwrap()).collect();
    assert_eq!(ids, vec![d.anchor, d.binary]);

    let id = d.propose_market(&carol, &[e3, e1]);
    let p = d.env.get::<Proposal>(&proposal_pda(id));
    assert_eq!(big(&check["goal"]), p.goal);
    assert_eq!(big(&check["ideal_sol"]), p.ideal_sol);

    let e = engine(&d.env, &users);
    let again = view(&e, "market_check", json!({ "event_ids": [e1, e3] }));
    assert_eq!(again["blocker"], json!(format!("ProposalExists({id})")));
    assert_eq!(again["live_proposal"], json!(id));
    let list = view(&e, "list_proposals", json!({ "filter": "live" }));
    assert_eq!(list["proposals"][0]["proposal_id"], json!(id));
    assert_eq!(list["proposals"][0]["status"], "pledging");
    assert_eq!(view(&e, "proposals_of_event", json!({ "event_id": e3 }))[0]["proposal_id"], json!(id));
    let related = view(&e, "related_markets", json!({ "scenario_id": d.binary }));
    assert_eq!(related["proposals"][0]["proposal_id"], json!(id));

    // a pledge preview, then the pledge, then the view
    let preview = view(&e, "pledge_preview", json!({ "proposal_id": id, "asset": "usdc", "amount": (200_000 * USDC).to_string() }));
    assert_eq!(preview["goal_reached_after"], false, "USDC alone does not open it: {preview}");
    d.pledge(&carol, id, 600 * SOL, 200_000 * USDC);
    let e = engine(&d.env, &users);
    let got = view(&e, "get_proposal", json!({ "proposal_id": id }));
    assert_eq!(got["status"], "ready", "{got}");
    assert_eq!(got["preview"]["can_open"], true);
    assert_eq!(got["preview"]["world_pools"].as_array().unwrap().len(), 4);
    assert_eq!(got["preview"]["odds_pools"].as_array().unwrap().len(), 3);
    let used_sol = big(&got["preview"]["used_sol"]);
    let pledge = view(&e, "pledge_of", json!({ "proposal_id": id, "account_id": carol.pk().to_string() }));
    assert_eq!(pledge["state"], "pledged");
    assert_eq!(big(&pledge["sol"]), 600 * SOL);
    let steps = view(&e, "open_steps", json!({ "proposal_id": id }));
    assert_eq!(steps["pools_to_create"], 7);

    let opener = d.env.user_with(1, 1);
    let market = d.open(&opener, id);
    let p = d.env.get::<Proposal>(&proposal_pda(id));
    assert_eq!(p.open.used_sol, used_sol, "the preview's plan is the opening's");

    let e = engine(&d.env, &users);
    let got = view(&e, "get_proposal", json!({ "proposal_id": id }));
    assert_eq!(got["status"], "opened");
    assert_eq!(got["opened"]["scenario_id"], json!(market));
    assert_eq!(got["preview"], Value::Null);
    let pledges = view(&e, "pledges_of", json!({ "account_id": carol.pk().to_string() }));
    assert_eq!(pledges[0]["state"], "seed");
    assert_eq!(big(&pledges[0]["shares"]), p.open.shares);
    assert!(big(&pledges[0]["unused_sol"]) + big(&pledges[0]["unused_usdc"]) > 0);
    let vault = view(&e, "seed_vault", json!({ "scenario_id": market }));
    assert_eq!(vault["proposal_id"], json!(id));
    assert_eq!(vault["positions"].as_array().unwrap().len(), 7);
    let exit = view(
        &e,
        "preview_seed_withdraw",
        json!({ "proposal_id": id, "account_id": carol.pk().to_string(), "shares": null }),
    );
    assert!(exit["locked_until_sec"].as_u64().unwrap() > d.env.now());
    let card = view(&e, "get_market", json!({ "scenario_id": market }));
    assert!(!card.is_null());

    // the preview's real outputs are what the withdrawal pays
    d.env.warp(p.seed_lock_sec + 1);
    d.env.open_ledger(&carol, market);
    let e = engine(&d.env, &users);
    let exit = view(
        &e,
        "preview_seed_withdraw",
        json!({ "proposal_id": id, "account_id": carol.pk().to_string(), "shares": null }),
    );
    assert_eq!(exit["locked_until_sec"], 0);
    let before = d.env.user(&carol.pk()).real;
    let i = ix(
        multiverse::accounts::SeedWithdraw {
            config: config_pda(),
            proposal: proposal_pda(id),
            pledge: pledge_pda(id, &carol.pk()),
            market: market_pda(market),
            user: user_pda(&carol.pk()),
            ledger: ledger_pda(market, &carol.pk()),
            owner: carol.pk(),
        },
        multiverse::instruction::SeedWithdraw {
            shares: None,
            min_sol_out: vec![0; 4],
            min_usdc_out: vec![0; 4],
        },
    );
    let i = writable(i, &d.env.pool_keys(market));
    let unused = (big(&pledges[0]["unused_sol"]), big(&pledges[0]["unused_usdc"]));
    d.env.ok(&[i], &[&carol.kp]);
    let after = d.env.user(&carol.pk()).real;
    assert_eq!(after[0] - before[0], big(&exit["sol_out"]) + unused.0);
    assert_eq!(after[1] - before[1], big(&exit["usdc_out"]) + unused.1);
}

#[test]
fn a_new_event_check_and_settling_what_ended() {
    let mut d = demo();
    let [_, e2, e3] = d.events;
    let bo = d.env.user_with(100, 100_000);
    d.env.deposit(&bo, 50, 50_000);
    let e = engine(&d.env, &[bo.pk()]);
    let terms = json!({ "odds0_bps": 4000, "mult_bps": [11500, 9000] });
    let ok = view(
        &e,
        "event_check",
        json!({ "question": "Will it rain?", "terms": terms, "deadline_sec": d.env.now() + 86_400 * 60 }),
    );
    assert_eq!(ok["blocker"], Value::Null, "{ok}");
    assert!(big(&ok["goal"]) > 0);
    let soon = view(&e, "event_check", json!({ "question": "Will it rain?", "terms": terms, "deadline_sec": d.env.now() + 60 }));
    assert!(soon["blocker"].as_str().unwrap().starts_with("DeadlineTooSoon"));
    let bad = view(
        &e,
        "event_check",
        json!({ "question": "Will it rain?", "terms": { "odds0_bps": 0, "mult_bps": [11500, 9000] }, "deadline_sec": d.env.now() + 86_400 * 60 }),
    );
    assert_eq!(bad["blocker"], "BadTerms(odds0)");

    let id = d.propose_market(&bo, &[e2, e3]);
    let p = d.env.get::<Proposal>(&proposal_pda(id));
    d.env.set_time(p.expires_at_sec + 1);
    let e = engine(&d.env, &[bo.pk()]);
    let got = view(&e, "get_proposal", json!({ "proposal_id": id }));
    assert_eq!(got["status"], "expired");
    let stale = view(&e, "settle_first", json!({ "account_id": bo.pk().to_string(), "event_ids": [e2, e3] }));
    assert_eq!(stale.as_array().unwrap().len(), 1);
    assert_eq!(stale[0]["proposal_id"], json!(id));
    assert_eq!(stale[0]["kind"], "market");
}
