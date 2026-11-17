//! Origami Verse on Solana: conditional verse tokens on up to three events (eight worlds), the event oracle with a
//! dispute window, constant-product pools with a TWAP, an order book, worst-world money markets in three tiers
//! and the Root LP vault, in one Anchor program. A port of the NEAR contract; see `docs/SOLANA-PORT.md`.

#![allow(clippy::result_large_err)]
#![allow(clippy::too_many_arguments)]
#![allow(unexpected_cfgs)]

use anchor_lang::prelude::*;

pub mod error;
pub mod heap;
pub mod instructions;
pub mod logic;
pub mod masks;
pub mod state;

use instructions::*;
use logic::lending::Receive;
use logic::router::PlanFill;
use state::*;

declare_id!("CQuFBtK9oT3B5pRPzwCxfZtApmXrQmCbADKZ9CBgeFYQ");

#[program]
pub mod multiverse {
    use super::*;

    // setup and controls ------------------------------------------------------------------------------------

    pub fn initialize(ctx: Context<Initialize>, dispute_window_sec: u64) -> Result<()> {
        instructions::admin::initialize(ctx, dispute_window_sec)
    }

    pub fn propose_owner(ctx: Context<OwnerOnly>, new_owner: Option<Pubkey>) -> Result<()> {
        instructions::admin::propose_owner(ctx, new_owner)
    }

    pub fn accept_owner(ctx: Context<AcceptOwner>) -> Result<()> {
        instructions::admin::accept_owner(ctx)
    }

    pub fn set_guardian(ctx: Context<OwnerOnly>, guardian: Option<Pubkey>) -> Result<()> {
        instructions::admin::set_guardian(ctx, guardian)
    }

    pub fn set_reporter(ctx: Context<OwnerOnly>, reporter: Option<Pubkey>) -> Result<()> {
        instructions::admin::set_reporter(ctx, reporter)
    }

    pub fn set_params(ctx: Context<OwnerOnly>, params: Params) -> Result<()> {
        instructions::admin::set_params(ctx, params)
    }

    pub fn set_dispute_window(ctx: Context<OwnerOnly>, dispute_window_sec: u64) -> Result<()> {
        instructions::admin::set_dispute_window(ctx, dispute_window_sec)
    }

    pub fn set_lending_params(ctx: Context<OwnerOnly>, params: LendingParams) -> Result<()> {
        instructions::admin::set_lending_params(ctx, params)
    }

    pub fn set_default_tier(ctx: Context<OwnerOnly>, tier: u8, config: TierConfig) -> Result<()> {
        instructions::admin::set_default_tier(ctx, tier, config)
    }

    pub fn set_default_price_config(ctx: Context<OwnerOnly>, cfg: MarketPriceCfg) -> Result<()> {
        instructions::admin::set_default_price_config(ctx, cfg)
    }

    pub fn set_reference_config(ctx: Context<OwnerOnly>, config: ReferenceConfig) -> Result<()> {
        instructions::admin::set_reference_config(ctx, config)
    }

    pub fn set_market_params(ctx: Context<OwnerOnly>, params: MarketParams) -> Result<()> {
        instructions::admin::set_market_params(ctx, params)
    }

    pub fn set_demo_record(ctx: Context<OwnerOnly>, record: String) -> Result<()> {
        instructions::admin::set_demo_record(ctx, record)
    }

    pub fn pause(ctx: Context<Pause>, flags: u32, reason: String) -> Result<()> {
        instructions::admin::pause(ctx, flags, reason)
    }

    pub fn unpause(ctx: Context<OwnerOnly>, flags: u32, liquidation_grace_sec: Option<u64>) -> Result<()> {
        instructions::admin::unpause(ctx, flags, liquidation_grace_sec)
    }

    pub fn set_tier_config(ctx: Context<OwnerMarket>, tier: u8, config: TierConfig) -> Result<()> {
        instructions::admin::set_tier_config(ctx, tier, config)
    }

    pub fn set_tier_frozen(ctx: Context<OwnerMarket>, tier: u8, frozen: bool) -> Result<()> {
        instructions::admin::set_tier_frozen(ctx, tier, frozen)
    }

    pub fn set_market_price_config(ctx: Context<OwnerMarket>, cfg: MarketPriceCfg) -> Result<()> {
        instructions::admin::set_market_price_config(ctx, cfg)
    }

    pub fn set_listed(ctx: Context<OwnerMarket>, listed: bool) -> Result<()> {
        instructions::admin::set_listed(ctx, listed)
    }

    pub fn set_lookup_table(ctx: Context<OwnerMarket>, table: Pubkey) -> Result<()> {
        instructions::admin::set_lookup_table(ctx, table)
    }

    // accounts and real tokens --------------------------------------------------------------------------------

    pub fn open_user(ctx: Context<OpenUser>) -> Result<()> {
        instructions::accounts::open_user(ctx)
    }

    pub fn open_ledger(ctx: Context<OpenLedger>, market_id: u64, owner: Pubkey) -> Result<()> {
        instructions::accounts::open_ledger(ctx, market_id, owner)
    }

    pub fn close_ledger(ctx: Context<CloseLedger>) -> Result<()> {
        instructions::accounts::close_ledger(ctx)
    }

    pub fn deposit(ctx: Context<DepositReal>, raw: u64) -> Result<()> {
        instructions::accounts::deposit(ctx, raw)
    }

    pub fn withdraw(ctx: Context<WithdrawReal>, amount: Option<u128>) -> Result<()> {
        instructions::accounts::withdraw(ctx, amount)
    }

    pub fn transfer_verse(ctx: Context<TransferVerse>, asset: Asset, mask: u8, amount: u128) -> Result<()> {
        instructions::accounts::transfer_verse(ctx, asset, mask, amount)
    }

    // events, markets, verse tokens ----------------------------------------------------------------------------

    pub fn create_event(
        ctx: Context<CreateEvent>,
        question: String,
        outcome_names: Vec<String>,
        rule: String,
        deadline_sec: u64,
        source: String,
        category: u8,
    ) -> Result<()> {
        instructions::events::create_event(ctx, question, outcome_names, rule, deadline_sec, source, category)
    }

    pub fn create_market<'info>(ctx: Context<'info, CreateMarket<'info>>) -> Result<()> {
        instructions::events::create_market(ctx)
    }

    pub fn report_outcome<'info>(ctx: Context<'info, EventAction<'info>>, outcome: u8, evidence: String) -> Result<()> {
        instructions::events::report_outcome(ctx, outcome, evidence)
    }

    pub fn dispute<'info>(ctx: Context<'info, EventAction<'info>>) -> Result<()> {
        instructions::events::dispute(ctx)
    }

    pub fn finalize<'info>(ctx: Context<'info, EventAction<'info>>) -> Result<()> {
        instructions::events::finalize(ctx)
    }

    pub fn admin_resolve<'info>(ctx: Context<'info, EventAction<'info>>, outcome: u8) -> Result<()> {
        instructions::events::admin_resolve(ctx, outcome)
    }

    pub fn report_reference(ctx: Context<Reference>, price: u128, observed_at: u64) -> Result<()> {
        instructions::events::report_reference(ctx, price, observed_at)
    }

    pub fn refresh_reference_pyth(ctx: Context<RefreshPyth>) -> Result<()> {
        instructions::events::refresh_reference_pyth(ctx)
    }

    pub fn split(ctx: Context<Verse>, asset: Asset, from_mask: u8, to_masks: Vec<u8>, amount: u128) -> Result<()> {
        instructions::events::split(ctx, asset, from_mask, to_masks, amount)
    }

    pub fn merge(ctx: Context<Verse>, asset: Asset, from_masks: Vec<u8>, to_mask: u8, amount: u128) -> Result<()> {
        instructions::events::merge(ctx, asset, from_masks, to_mask, amount)
    }

    pub fn redeem(ctx: Context<Verse>, asset: Asset, mask: u8, amount: u128) -> Result<()> {
        instructions::events::redeem(ctx, asset, mask, amount)
    }

    // pools ---------------------------------------------------------------------------------------------------

    pub fn create_pool(ctx: Context<CreatePool>, kind: PoolKind, amount0: u128, amount1: u128) -> Result<()> {
        instructions::pools::create_pool(ctx, kind, amount0, amount1)
    }

    pub fn open_position(ctx: Context<OpenPosition>, pool_id: u64) -> Result<()> {
        instructions::pools::open_position(ctx, pool_id)
    }

    pub fn add_liquidity(ctx: Context<Liquidity>, amount0: u128, amount1: u128, min_liquidity: u128) -> Result<()> {
        instructions::pools::add_liquidity(ctx, amount0, amount1, min_liquidity)
    }

    pub fn remove_liquidity(ctx: Context<Liquidity>, liquidity: u128, min0: u128, min1: u128) -> Result<()> {
        instructions::pools::remove_liquidity(ctx, liquidity, min0, min1)
    }

    pub fn swap(ctx: Context<Swap>, zero_for_one: bool, amount_in: u128, min_out: u128) -> Result<()> {
        instructions::pools::swap(ctx, zero_for_one, amount_in, min_out)
    }

    // order book ----------------------------------------------------------------------------------------------

    pub fn open_book(ctx: Context<OpenBook>, mask: u8) -> Result<()> {
        instructions::orders::open_book(ctx, mask)
    }

    pub fn post_order(
        ctx: Context<BookAction>,
        side: Side,
        price: u128,
        amount: u128,
        expiry_sec: u64,
        from_real: bool,
    ) -> Result<()> {
        instructions::orders::post_order(ctx, side, price, amount, expiry_sec, from_real)
    }

    pub fn cancel_order(ctx: Context<BookAction>, order_id: u64) -> Result<()> {
        instructions::orders::cancel_order(ctx, order_id)
    }

    pub fn settle_orders(ctx: Context<BookAction>) -> Result<()> {
        instructions::orders::settle_orders(ctx)
    }

    pub fn fill_order(ctx: Context<BookAction>, order_id: u64, amount: u128, limit_price: u128) -> Result<()> {
        instructions::orders::fill_order(ctx, order_id, amount, limit_price)
    }

    // router and Root LP --------------------------------------------------------------------------------------

    pub fn conditional_trade<'info>(
        ctx: Context<'info, RouterAction<'info>>,
        buy: bool,
        amount: u128,
        mask: u8,
        plans: Vec<Vec<PlanFill>>,
        min_out: Vec<u128>,
        to_lending: bool,
        borrow: u128,
    ) -> Result<()> {
        instructions::router::conditional_trade(ctx, buy, amount, mask, plans, min_out, to_lending, borrow)
    }

    pub fn close_after_resolution(ctx: Context<RouterAction>, budget: Option<u128>) -> Result<()> {
        instructions::router::close_after_resolution(ctx, budget)
    }

    pub fn open_root_share(ctx: Context<OpenRootShare>) -> Result<()> {
        instructions::router::open_root_share(ctx)
    }

    pub fn root_deposit<'info>(ctx: Context<'info, RootLp<'info>>, sol: u128, usdc: u128, min_shares: u128) -> Result<()> {
        instructions::router::root_deposit(ctx, sol, usdc, min_shares)
    }

    pub fn root_withdraw<'info>(
        ctx: Context<'info, RootLp<'info>>,
        shares: u128,
        min_sol_out: Vec<u128>,
        min_usdc_out: Vec<u128>,
    ) -> Result<()> {
        instructions::router::root_withdraw(ctx, shares, min_sol_out, min_usdc_out)
    }

    // lending -------------------------------------------------------------------------------------------------

    pub fn open_loan(ctx: Context<OpenLoan>, tier: u8) -> Result<()> {
        instructions::lending::open_loan(ctx, tier)
    }

    pub fn open_deposit(ctx: Context<OpenDeposit>, tier: u8) -> Result<()> {
        instructions::lending::open_deposit(ctx, tier)
    }

    pub fn supply(ctx: Context<SupplyAction>, amount: u128) -> Result<()> {
        instructions::lending::supply(ctx, amount)
    }

    pub fn withdraw_supply(ctx: Context<SupplyAction>, amount: Option<u128>) -> Result<()> {
        instructions::lending::withdraw_supply(ctx, amount)
    }

    pub fn fund_insurance(ctx: Context<Insurance>, tier: u8, amount: u128) -> Result<()> {
        instructions::lending::fund_insurance(ctx, tier, amount)
    }

    pub fn withdraw_insurance(ctx: Context<Insurance>, tier: u8, amount: u128) -> Result<()> {
        instructions::lending::withdraw_insurance(ctx, tier, amount)
    }

    pub fn deposit_collateral(ctx: Context<LoanAction>, piece: CollateralKey, amount: u128) -> Result<()> {
        instructions::lending::deposit_collateral(ctx, piece, amount)
    }

    pub fn withdraw_collateral<'info>(
        ctx: Context<'info, LoanAction<'info>>,
        piece: CollateralKey,
        amount: u128,
    ) -> Result<()> {
        instructions::lending::withdraw_collateral(ctx, piece, amount)
    }

    pub fn borrow<'info>(ctx: Context<'info, LoanAction<'info>>, amount: u128) -> Result<()> {
        instructions::lending::borrow(ctx, amount)
    }

    pub fn repay(ctx: Context<Repay>, max_amount: u128) -> Result<()> {
        instructions::lending::repay(ctx, max_amount)
    }

    pub fn liquidate<'info>(
        ctx: Context<'info, Liquidate<'info>>,
        repay: Option<u128>,
        budget: u128,
        receive: Receive,
        min_out: Option<u128>,
    ) -> Result<()> {
        instructions::lending::liquidate(ctx, repay, budget, receive, min_out)
    }

    pub fn write_off_bad_debt<'info>(ctx: Context<'info, WriteOff<'info>>) -> Result<()> {
        instructions::lending::write_off_bad_debt(ctx)
    }

    pub fn accrue(ctx: Context<Accrue>) -> Result<()> {
        instructions::lending::accrue(ctx)
    }

    // ---- proposals and pledges ----

    #[allow(clippy::too_many_arguments)]
    pub fn propose_event<'info>(
        ctx: Context<'info, ProposeEvent<'info>>,
        question: String,
        outcome_names: Vec<String>,
        rule: String,
        source: String,
        deadline_sec: u64,
        category: u8,
        terms: OpeningTerms,
    ) -> Result<()> {
        instructions::catalog::propose_event(ctx, question, outcome_names, rule, source, deadline_sec, category, terms)
    }

    pub fn propose_market<'info>(ctx: Context<'info, ProposeMarket<'info>>, event_ids: Vec<u64>) -> Result<()> {
        instructions::catalog::propose_market(ctx, event_ids)
    }

    pub fn cancel_proposal<'info>(ctx: Context<'info, ProposalEnd<'info>>) -> Result<()> {
        instructions::catalog::cancel_proposal(ctx)
    }

    pub fn reject_proposal<'info>(ctx: Context<'info, ProposalEnd<'info>>, forfeit_bond: bool) -> Result<()> {
        instructions::catalog::reject_proposal(ctx, forfeit_bond)
    }

    pub fn settle_proposal<'info>(ctx: Context<'info, ProposalEnd<'info>>) -> Result<()> {
        instructions::catalog::settle_proposal(ctx)
    }

    pub fn approve_proposal<'info>(ctx: Context<'info, ApproveProposal<'info>>, terms: Option<OpeningTerms>) -> Result<()> {
        instructions::catalog::approve_proposal(ctx, terms)
    }

    pub fn top_up_proposal(ctx: Context<TopUpProposal>, lamports: u64) -> Result<()> {
        instructions::catalog::top_up_proposal(ctx, lamports)
    }

    pub fn pledge<'info>(ctx: Context<'info, PledgeIn<'info>>, asset: Asset, amount: u128) -> Result<()> {
        instructions::catalog::pledge(ctx, asset, amount)
    }

    pub fn withdraw_pledge<'info>(ctx: Context<'info, PledgeOut<'info>>, sol: Option<u128>, usdc: Option<u128>) -> Result<()> {
        instructions::catalog::withdraw_pledge(ctx, sol, usdc)
    }

    pub fn claim_unused(ctx: Context<PledgeOut>) -> Result<()> {
        instructions::catalog::claim_unused(ctx)
    }

    pub fn seed_withdraw<'info>(
        ctx: Context<'info, SeedWithdraw<'info>>,
        shares: Option<u128>,
        min_sol_out: Vec<u128>,
        min_usdc_out: Vec<u128>,
    ) -> Result<()> {
        instructions::catalog::seed_withdraw(ctx, shares, min_sol_out, min_usdc_out)
    }

    pub fn open_market_proposal<'info>(ctx: Context<'info, OpenMarketProposal<'info>>) -> Result<()> {
        instructions::catalog::open_market_proposal(ctx)
    }

    pub fn open_event_proposal<'info>(ctx: Context<'info, OpenEventProposal<'info>>) -> Result<()> {
        instructions::catalog::open_event_proposal(ctx)
    }

    pub fn open_pools(ctx: Context<OpenPools>) -> Result<()> {
        instructions::catalog::open_pools(ctx)
    }
}
