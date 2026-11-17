//! Proposals and pledges on the built program: a combination proposed, pledged to, opened by the crank and paid
//! back to its pledgers; a new event reviewed, approved and opened; cancelling and expiring.

mod common;

use anchor_lang::prelude::Pubkey;
use anchor_lang::prelude::AccountMeta;
use anchor_lang::solana_program::instruction::Instruction;
use common::*;
use common::WAD;
use multiverse::state::*;
use solana_keypair::Keypair;
use solana_signer::Signer;

const SOL: u128 = WAD;
const USDC: u128 = WAD;

fn proposal_pda(id: u64) -> Pubkey {
    pda(&[PROPOSAL_SEED, &id.to_le_bytes()])
}

fn pledge_pda(id: u64, owner: &Pubkey) -> Pubkey {
    pda(&[PLEDGE_SEED, &id.to_le_bytes(), owner.as_ref()])
}

fn set_pda(ids: &[u64]) -> Pubkey {
    pda(&[SET_SEED, &set_seed(ids)])
}

fn question_pda(q: &str) -> Pubkey {
    pda(&[QUESTION_SEED, &question_hash(q)])
}

fn writable(mut i: Instruction, keys: &[Pubkey]) -> Instruction {
    i.accounts.extend(keys.iter().map(|k| AccountMeta::new(*k, false)));
    i
}

fn readonly(mut i: Instruction, keys: &[Pubkey]) -> Instruction {
    i.accounts.extend(keys.iter().map(|k| AccountMeta::new_readonly(*k, false)));
    i
}

struct Demo {
    env: Env,
    admin: User,
    /// The 2x2 market on `e1`, `e2` (the anchor) and the binary market on `e3`.
    anchor: u64,
    binary: u64,
    events: [u64; 3],
}

/// Two markets with every pool at 150 USDC/SOL, old enough to price an opening; market 1 is the anchor.
fn demo() -> Demo {
    let mut env = Env::new();
    let admin = env.admin_user(20_000, 20_000_000);
    env.deposit(&admin, 4_000, 4_000_000);
    let e1 = env.create_event("Will A happen?");
    let e2 = env.create_event("Will B happen?");
    let e3 = env.create_event("Will C happen?");
    let anchor = env.create_market(&[e1, e2]);
    env.open_ledger(&admin, anchor);
    env.split(&admin, anchor, Asset::Sol, 0xF, &[1, 2, 4, 8], 1_000 * SOL);
    env.split(&admin, anchor, Asset::Usdc, 0xF, &[1, 2, 4, 8], 500_000 * USDC);
    env.split(&admin, anchor, Asset::Usdc, 0xF, &[0x3, 0xC], 100_000 * USDC);
    for w in 0..4u8 {
        env.create_pool(anchor, PoolKind::Within { world: w }, 400 * SOL, 60_000 * USDC);
    }
    env.create_pool(anchor, PoolKind::Between { mask0: 0x3, mask1: 0xC }, 50_000 * USDC, 50_000 * USDC);
    env.create_pool(anchor, PoolKind::Between { mask0: 0x1, mask1: 0x2 }, 50_000 * USDC, 50_000 * USDC);
    env.create_pool(anchor, PoolKind::Between { mask0: 0x4, mask1: 0x8 }, 50_000 * USDC, 50_000 * USDC);
    let binary = env.create_market(&[e3]);
    env.open_ledger(&admin, binary);
    env.split(&admin, binary, Asset::Sol, 0x3, &[1, 2], 1_000 * SOL);
    env.split(&admin, binary, Asset::Usdc, 0x3, &[1, 2], 300_000 * USDC);
    env.create_pool(binary, PoolKind::Within { world: 0 }, 400 * SOL, 60_000 * USDC);
    env.create_pool(binary, PoolKind::Within { world: 1 }, 400 * SOL, 60_000 * USDC);
    env.create_pool(binary, PoolKind::Between { mask0: 1, mask1: 2 }, 50_000 * USDC, 50_000 * USDC);
    let mut params = env.config().market_params;
    params.anchors = [anchor, 0, 0];
    let owner = env.admin.insecure_clone();
    let i = ix(
        multiverse::accounts::OwnerOnly {
            config: config_pda(),
            owner: owner.pubkey(),
        },
        multiverse::instruction::SetMarketParams { params },
    );
    env.ok(&[i], &[&owner]);
    env.warp(1_900);
    Demo {
        env,
        admin,
        anchor,
        binary,
        events: [e1, e2, e3],
    }
}

impl Demo {
    /// The markets and pools pricing an opening (both markets and all their pools).
    fn pricing(&self) -> Vec<Pubkey> {
        let mut keys = vec![market_pda(self.anchor), market_pda(self.binary)];
        keys.extend(self.env.pool_keys(self.anchor));
        keys.extend(self.env.pool_keys(self.binary));
        keys
    }

    fn propose_market(&mut self, u: &User, ids: &[u64]) -> u64 {
        let id = self.env.config().proposal_count + 1;
        let i = ix(
            multiverse::accounts::ProposeMarket {
                config: config_pda(),
                proposal: proposal_pda(id),
                index: set_pda(ids),
                user: user_pda(&u.pk()),
                proposer: u.pk(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::ProposeMarket { event_ids: ids.to_vec() },
        );
        let events: Vec<Pubkey> = ids.iter().map(|e| event_pda(*e)).collect();
        let i = readonly(writable(i, &events), &self.pricing());
        let kp = u.kp.insecure_clone();
        self.env.ok(&[i], &[&kp]);
        id
    }

    fn proposal(&self, id: u64) -> Proposal {
        self.env.get(&proposal_pda(id))
    }

    fn event_keys(&self, p: &Proposal) -> Vec<Pubkey> {
        p.events().iter().map(|e| event_pda(*e)).collect()
    }

    fn pledge_ix(&self, u: &User, id: u64, asset: Asset, amount: u128) -> Instruction {
        let i = ix(
            multiverse::accounts::PledgeIn {
                config: config_pda(),
                proposal: proposal_pda(id),
                pledge: pledge_pda(id, &u.pk()),
                user: user_pda(&u.pk()),
                owner: u.pk(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::Pledge { asset, amount },
        );
        let p = self.proposal(id);
        readonly(i, &self.event_keys(&p))
    }

    fn pledge(&mut self, u: &User, id: u64, sol: u128, usdc: u128) {
        let ixs = vec![self.pledge_ix(u, id, Asset::Sol, sol), self.pledge_ix(u, id, Asset::Usdc, usdc)];
        let kp = u.kp.insecure_clone();
        self.env.ok(&ixs, &[&kp]);
    }

    fn pledge_out(&self, u: &User, id: u64) -> multiverse::accounts::PledgeOut {
        multiverse::accounts::PledgeOut {
            config: config_pda(),
            proposal: proposal_pda(id),
            pledge: pledge_pda(id, &u.pk()),
            user: user_pda(&u.pk()),
            owner: u.pk(),
        }
    }

    fn end_accounts(&self, id: u64, index: Pubkey, caller: Pubkey) -> multiverse::accounts::ProposalEnd {
        let p = self.proposal(id);
        multiverse::accounts::ProposalEnd {
            config: config_pda(),
            proposal: proposal_pda(id),
            index,
            proposer_user: user_pda(&p.proposer),
            proposer: p.proposer,
            caller,
        }
    }

    /// Opens a proposal: the market, then every pool, by `opener`.
    fn open(&mut self, opener: &User, id: u64) -> u64 {
        let p = self.proposal(id);
        let config = self.env.config();
        let market = config.market_count + 1;
        let first = match p.kind {
            ProposalKind::Market => readonly(
                writable(
                    ix(
                        multiverse::accounts::OpenMarketProposal {
                            config: config_pda(),
                            proposal: proposal_pda(id),
                            market: market_pda(market),
                            index: set_pda(&p.events()),
                            payer: opener.pk(),
                            system_program: SYSTEM_PROGRAM,
                        },
                        multiverse::instruction::OpenMarketProposal {},
                    ),
                    &self.event_keys(&p),
                ),
                &self.pricing(),
            ),
            ProposalKind::NewEvent => readonly(
                ix(
                    multiverse::accounts::OpenEventProposal {
                        config: config_pda(),
                        proposal: proposal_pda(id),
                        event: event_pda(config.event_count + 1),
                        market: market_pda(market),
                        index: question_pda(&p.question),
                        payer: opener.pk(),
                        system_program: SYSTEM_PROGRAM,
                    },
                    multiverse::instruction::OpenEventProposal {},
                ),
                &self.pricing(),
            ),
        };
        let kp = opener.kp.insecure_clone();
        self.env.ok(&[first], &[&kp]);
        let pools = self.proposal(id).pending.len();
        assert_eq!(pools, 2 * usize::from(p.world_count) - 1);
        for _ in 0..pools {
            let n = self.env.config().pool_count + 1;
            let i = ix(
                multiverse::accounts::OpenPools {
                    config: config_pda(),
                    proposal: proposal_pda(id),
                    market: market_pda(market),
                    pool: pool_pda(n),
                    proposer_user: user_pda(&p.proposer),
                    proposer: p.proposer,
                    payer: opener.pk(),
                    system_program: SYSTEM_PROGRAM,
                },
                multiverse::instruction::OpenPools {},
            );
            self.env.ok(&[i], &[&kp]);
        }
        market
    }
}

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
