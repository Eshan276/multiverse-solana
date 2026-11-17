//! Proposals and pledges on the built program: a combination proposed, pledged to, opened by the crank and paid
//! back to its pledgers; a new event reviewed, approved and opened; cancelling and expiring.

mod common;

use common::catalog::*;
use common::*;
use multiverse::state::*;
use solana_keypair::Keypair;
use solana_signer::Signer;

const SOL: u128 = common::WAD;
const USDC: u128 = common::WAD;

#[test]
fn a_combination_opens_from_its_pledges_and_pays_them_back() {
    let mut d = demo();
    let [e1, _, e3] = d.events;
    let carol = d.env.user_with(5_000, 2_000_000);
    d.env.deposit(&carol, 3_000, 1_000_000);
    let wallet_before = d.env.svm.get_balance(&carol.pk()).unwrap();
    let id = d.propose_market(&carol, &[e3, e1]);
    let p = d.proposal(id);
    assert_eq!(p.status, ProposalStatus::Pledging);
    assert_eq!(p.event_ids, [e1, e3, 0]);
    assert_eq!(p.world_count, 4);
    assert!(p.goal >= 10_000 * USDC, "goal {}", p.goal);
    assert!(d.env.get::<Event>(&event_pda(e1)).live_proposals.contains(&id));
    let held = d.env.svm.get_balance(&proposal_pda(id)).unwrap();
    let params = d.env.config().market_params;
    assert!(held >= params.bond_market + params.reserve_for(4));
    assert!(wallet_before - d.env.svm.get_balance(&carol.pk()).unwrap() >= params.bond_market + params.reserve_for(4));

    // the same set again is refused while the first lives
    let dave = d.env.user_with(100, 100_000);
    let again = {
        let id2 = d.env.config().proposal_count + 1;
        let i = ix(
            multiverse::accounts::ProposeMarket {
                config: config_pda(),
                proposal: proposal_pda(id2),
                index: set_pda(&[e1, e3]),
                user: user_pda(&dave.pk()),
                proposer: dave.pk(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::ProposeMarket { event_ids: vec![e1, e3] },
        );
        readonly(writable(i, &[event_pda(e1), event_pda(e3)]), &d.pricing())
    };
    d.env.fails(&[again], &[&dave.kp], "ProposalExists");

    // pledges below the goal cannot open
    d.pledge(&carol, id, 10 * SOL, 1_000 * USDC);
    let early = ix(
        multiverse::accounts::OpenMarketProposal {
            config: config_pda(),
            proposal: proposal_pda(id),
            market: market_pda(3),
            index: set_pda(&[e1, e3]),
            payer: carol.pk(),
            system_program: SYSTEM_PROGRAM,
        },
        multiverse::instruction::OpenMarketProposal {},
    );
    let early = readonly(writable(early, &[event_pda(e1), event_pda(e3)]), &d.pricing());
    d.env.fails(&[early], &[&carol.kp], "GoalNotReached");

    // a pledger takes part back before the opening
    let w = ix(d.pledge_out(&carol, id), multiverse::instruction::WithdrawPledge { sol: Some(5 * SOL), usdc: None });
    let w = readonly(w, &[event_pda(e1), event_pda(e3)]);
    d.env.ok(&[w], &[&carol.kp]);
    assert_eq!(d.env.get::<Pledge>(&pledge_pda(id, &carol.pk())).sol, 5 * SOL);
    assert_eq!(d.proposal(id).escrow_usdc, 0);

    d.pledge(&carol, id, 600 * SOL, 200_000 * USDC);
    let real_before = d.env.user(&carol.pk()).real;
    let opener = d.env.user_with(1, 1);
    let opener_before = d.env.svm.get_balance(&opener.pk()).unwrap();
    let proposer_before = d.env.svm.get_balance(&carol.pk()).unwrap();
    let market = d.open(&opener, id);

    let p = d.proposal(id);
    assert_eq!(p.status, ProposalStatus::Opened);
    assert_eq!(p.open.market_id, market);
    assert_eq!((p.bond, p.reserve), (0, 0));
    let m = d.env.market(market);
    assert!(m.listed);
    assert_eq!(m.origin, MarketOrigin::Pledged);
    assert_eq!(m.event_ids, vec![e1, e3]);
    assert_eq!(m.pool_ids.len(), 7);
    d.env.check_backing(market);
    let vault = m.seed.clone().unwrap();
    assert_eq!(vault.supply, p.open.shares);
    assert!(p.open.shares > 0);
    // the opener paid the rent and the reserve paid it back (all but the fees)
    let opener_after = d.env.svm.get_balance(&opener.pk()).unwrap();
    assert!(opener_before - opener_after < 100_000, "opener spent {}", opener_before - opener_after);
    // the proposer got the bond and what the reserve did not spend
    assert!(d.env.svm.get_balance(&carol.pk()).unwrap() > proposer_before);
    let ev = d.env.get::<Event>(&event_pda(e3));
    assert!(ev.market_ids.contains(&market));
    assert!(!ev.live_proposals.contains(&id));
    assert_eq!(d.env.user(&carol.pk()).live_proposals, 0);

    // pledges are frozen after the opening
    let late = readonly(
        ix(d.pledge_out(&carol, id), multiverse::instruction::WithdrawPledge { sol: None, usdc: None }),
        &[event_pda(e1), event_pda(e3)],
    );
    d.env.fails(&[late], &[&carol.kp], "AlreadyOpen");

    // the unused part comes back
    d.env.ok(&[ix(d.pledge_out(&carol, id), multiverse::instruction::ClaimUnused {})], &[&carol.kp]);
    let real_mid = d.env.user(&carol.pk()).real;
    assert!(real_mid[0] + real_mid[1] > real_before[0] + real_before[1], "unused came back");

    // the seed stays locked, then comes back as real assets and world tokens
    d.env.open_ledger(&carol, market);
    let seed_ix = |d: &Demo| {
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
        writable(i, &d.env.pool_keys(market))
    };
    let locked = seed_ix(&d);
    d.env.fails(&[locked], &[&carol.kp], "SeedLocked");
    d.env.warp(p.seed_lock_sec + 1);
    let out = seed_ix(&d);
    d.env.ok(&[out], &[&carol.kp]);
    let real_after = d.env.user(&carol.pk()).real;
    assert!(real_after[0] > real_mid[0] && real_after[1] > real_mid[1]);
    assert!(!d.env.exists(&pledge_pda(id, &carol.pk())), "the finished pledge is closed");
    let m = d.env.market(market);
    assert_eq!(m.seed.unwrap().supply, 0);
    d.env.check_backing(market);
    assert_eq!(d.env.user(&carol.pk()).pledges, 0);
}

#[test]
fn a_new_event_is_reviewed_approved_and_opened() {
    let mut d = demo();
    let ravi = d.env.user_with(5_000, 2_000_000);
    d.env.deposit(&ravi, 3_000, 1_000_000);
    let question = "Will the network ship Alpenglow this year?";
    let id = d.env.config().proposal_count + 1;
    let deadline = d.env.now() + 86_400 * 60;
    let i = readonly(
        ix(
            multiverse::accounts::ProposeEvent {
                config: config_pda(),
                proposal: proposal_pda(id),
                index: question_pda(question),
                user: user_pda(&ravi.pk()),
                proposer: ravi.pk(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::ProposeEvent {
                question: question.into(),
                outcome_names: vec!["No".into(), "Yes".into()],
                rule: "Resolves Yes if the release ships on mainnet.".into(),
                source: "https://example.org/alpenglow".into(),
                deadline_sec: deadline,
                category: 1,
                terms: OpeningTerms {
                    odds0_bps: 4_000,
                    mult_bps: [11_500, 9_000],
                },
            },
        ),
        &d.pricing(),
    );
    d.env.ok(&[i], &[&ravi.kp]);
    assert_eq!(d.proposal(id).status, ProposalStatus::Review);

    // pledges are taken in review, but it cannot open before approval
    d.pledge(&ravi, id, 500 * SOL, 150_000 * USDC);
    let approve = |d: &Demo| {
        let p = d.proposal(id);
        ix(
            multiverse::accounts::ApproveProposal {
                config: config_pda(),
                proposal: proposal_pda(id),
                proposer: p.proposer,
                owner: d.env.admin.pubkey(),
            },
            multiverse::instruction::ApproveProposal { terms: None },
        )
    };
    let wallet = d.env.svm.get_balance(&ravi.pk()).unwrap();
    let owner = d.env.admin.insecure_clone();
    let i = approve(&d);
    d.env.ok(&[i], &[&owner]);
    let p = d.proposal(id);
    assert_eq!(p.status, ProposalStatus::Pledging);
    assert_eq!(p.bond, 0);
    assert_eq!(d.env.svm.get_balance(&ravi.pk()).unwrap() - wallet, d.env.config().market_params.bond_new_event);

    let opener = d.env.user_with(1, 1);
    let market = d.open(&opener, id);
    let p = d.proposal(id);
    assert_eq!(p.status, ProposalStatus::Opened);
    let eid = p.event_ids[0];
    let e = d.env.get::<Event>(&event_pda(eid));
    assert_eq!(e.question, question);
    assert_eq!(e.proposer, Some(ravi.pk()));
    assert_eq!(e.market_ids, vec![market]);
    let m = d.env.market(market);
    assert_eq!(m.world_count, 2);
    assert_eq!(m.pool_ids.len(), 3);
    d.env.check_backing(market);
    // the question is free again
    assert_eq!(d.env.get::<ProposalIndex>(&question_pda(question)).proposal_id, 0);
    let _ = d.admin.pk();
}

#[test]
fn cancelling_and_expiring() {
    let mut d = demo();
    let [e1, e2, e3] = d.events;
    let bo = d.env.user_with(100, 100_000);
    d.env.deposit(&bo, 50, 50_000);

    // cancelled with no pledges: the reserve comes back, a combination's bond is forfeited
    let id = d.propose_market(&bo, &[e2, e3]);
    let before = d.env.svm.get_balance(&bo.pk()).unwrap();
    let config_before = d.env.svm.get_balance(&config_pda()).unwrap();
    let p = d.proposal(id);
    let i = writable(
        ix(d.end_accounts(id, set_pda(&[e2, e3]), bo.pk()), multiverse::instruction::CancelProposal {}),
        &d.event_keys(&p),
    );
    d.env.ok(&[i], &[&bo.kp]);
    let p = d.proposal(id);
    assert_eq!(p.status, ProposalStatus::Cancelled);
    let params = d.env.config().market_params;
    assert_eq!(d.env.svm.get_balance(&bo.pk()).unwrap() - before, params.reserve_for(4) - 5_000);
    assert_eq!(d.env.svm.get_balance(&config_pda()).unwrap() - config_before, params.bond_market);
    assert_eq!(d.env.get::<ProposalIndex>(&set_pda(&[e2, e3])).proposal_id, 0);
    assert!(d.env.get::<Event>(&event_pda(e2)).live_proposals.is_empty());

    // the set can be proposed again; it expires unopened and its pledge comes back whole
    let id = d.propose_market(&bo, &[e2, e3]);
    d.pledge(&bo, id, 5 * SOL, 100 * USDC);
    let p = d.proposal(id);
    d.env.set_time(p.expires_at_sec + 1);
    let carl = Keypair::new();
    d.env.svm.airdrop(&carl.pubkey(), 1_000_000_000).unwrap();
    let i = writable(
        ix(d.end_accounts(id, set_pda(&[e2, e3]), carl.pubkey()), multiverse::instruction::SettleProposal {}),
        &d.event_keys(&p),
    );
    d.env.ok(&[i], &[&carl]);
    let p = d.proposal(id);
    assert_eq!(p.status, ProposalStatus::Expired);
    let real = d.env.user(&bo.pk()).real;
    let i = readonly(
        ix(d.pledge_out(&bo, id), multiverse::instruction::WithdrawPledge { sol: Some(1), usdc: None }),
        &d.event_keys(&p),
    );
    d.env.ok(&[i], &[&bo.kp]);
    let after = d.env.user(&bo.pk()).real;
    assert_eq!(after[0] - real[0], 5 * SOL);
    assert_eq!(after[1] - real[1], 100 * USDC);
    assert_eq!(d.env.user(&bo.pk()).live_proposals, 0);
    let _ = e1;
}
