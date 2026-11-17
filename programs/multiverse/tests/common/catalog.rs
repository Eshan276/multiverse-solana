//! Proposals and pledges: a demo with two priced markets, and helpers to propose, pledge and open.

use anchor_lang::prelude::Pubkey;
use anchor_lang::prelude::AccountMeta;
use anchor_lang::solana_program::instruction::Instruction;
use super::*;
use multiverse::state::*;
use solana_signer::Signer;

const SOL: u128 = super::WAD;
const USDC: u128 = super::WAD;

pub fn proposal_pda(id: u64) -> Pubkey {
    pda(&[PROPOSAL_SEED, &id.to_le_bytes()])
}

pub fn pledge_pda(id: u64, owner: &Pubkey) -> Pubkey {
    pda(&[PLEDGE_SEED, &id.to_le_bytes(), owner.as_ref()])
}

pub fn set_pda(ids: &[u64]) -> Pubkey {
    pda(&[SET_SEED, &set_seed(ids)])
}

pub fn question_pda(q: &str) -> Pubkey {
    pda(&[QUESTION_SEED, &question_hash(q)])
}

pub fn writable(mut i: Instruction, keys: &[Pubkey]) -> Instruction {
    i.accounts.extend(keys.iter().map(|k| AccountMeta::new(*k, false)));
    i
}

pub fn readonly(mut i: Instruction, keys: &[Pubkey]) -> Instruction {
    i.accounts.extend(keys.iter().map(|k| AccountMeta::new_readonly(*k, false)));
    i
}

pub struct Demo {
    pub env: Env,
    pub admin: User,
    /// The 2x2 market on `e1`, `e2` (the anchor) and the binary market on `e3`.
    pub anchor: u64,
    pub binary: u64,
    pub events: [u64; 3],
}

/// Two markets with every pool at 150 USDC/SOL, old enough to price an opening; market 1 is the anchor.
pub fn demo() -> Demo {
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
    pub fn pricing(&self) -> Vec<Pubkey> {
        let mut keys = vec![market_pda(self.anchor), market_pda(self.binary)];
        keys.extend(self.env.pool_keys(self.anchor));
        keys.extend(self.env.pool_keys(self.binary));
        keys
    }

    pub fn propose_market(&mut self, u: &User, ids: &[u64]) -> u64 {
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

    pub fn proposal(&self, id: u64) -> Proposal {
        self.env.get(&proposal_pda(id))
    }

    pub fn event_keys(&self, p: &Proposal) -> Vec<Pubkey> {
        p.events().iter().map(|e| event_pda(*e)).collect()
    }

    pub fn pledge_ix(&self, u: &User, id: u64, asset: Asset, amount: u128) -> Instruction {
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

    pub fn pledge(&mut self, u: &User, id: u64, sol: u128, usdc: u128) {
        let ixs = vec![self.pledge_ix(u, id, Asset::Sol, sol), self.pledge_ix(u, id, Asset::Usdc, usdc)];
        let kp = u.kp.insecure_clone();
        self.env.ok(&ixs, &[&kp]);
    }

    pub fn pledge_out(&self, u: &User, id: u64) -> multiverse::accounts::PledgeOut {
        multiverse::accounts::PledgeOut {
            config: config_pda(),
            proposal: proposal_pda(id),
            pledge: pledge_pda(id, &u.pk()),
            user: user_pda(&u.pk()),
            owner: u.pk(),
        }
    }

    pub fn end_accounts(&self, id: u64, index: Pubkey, caller: Pubkey) -> multiverse::accounts::ProposalEnd {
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
    pub fn open(&mut self, opener: &User, id: u64) -> u64 {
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

