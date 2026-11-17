//! Errors. Every failure has a code (an Anchor error, named as on NEAR so the app's plain-word mapping carries
//! over) and, where NEAR wrote arguments into the message, a detail such as `TooLittleReceived(5, 7)`.
//!
//! The protocol logic returns [`Fail`]. An instruction turns it into an Anchor error and logs the detail first, so a
//! failed transaction's logs read `Error: TooLittleReceived(5, 7)` and then Anchor's own line with the code. The
//! WASM views keep the detail as the string NEAR returned in quotes (`liquidation_quote.error`).

use anchor_lang::prelude::*;

#[error_code]
pub enum MvError {
    // arithmetic and generic input
    ArithmeticOverflow,
    ArithmeticUnderflow,
    ZeroAmount,
    ZeroPrice,
    ZeroValue,
    LengthMismatch,
    EmptyText,
    TextTooLong,
    EmptyBatch,
    TooManyIds,
    BadLimit,
    MathError,
    // access
    NotOwner,
    NotGuardian,
    NotPendingOwner,
    NoPendingOwner,
    NotReporter,
    NotProposer,
    NotMaker,
    GuardianCannotPauseExit,
    EmptyPauseFlags,
    Paused,
    LiquidationGrace,
    WrongAccount,
    WrongMint,
    WrongAsset,
    AlreadyInitialized,
    // masks and core
    InvalidMask,
    InvalidWorld,
    InvalidOutcome,
    DeadVerse,
    NoTokenForRoot,
    NotCollapsed,
    NotStrictSubset,
    NotDisjoint,
    DoesNotCover,
    EmptyPartition,
    BadEventCount,
    DuplicateEvent,
    EventNotOpen,
    EventNotInScenario,
    EventAlreadyResolved,
    TooManyWorlds,
    TooManyScenarios,
    UnknownEvent,
    UnknownScenario,
    InsufficientBalance,
    LedgerFull,
    SeedCoverage,
    SelfTransfer,
    NotBinary,
    // oracle
    AlreadyFinalized,
    NoOpenProposal,
    DisputeWindowOver,
    DisputeWindowNotOver,
    EvidenceTooLong,
    WrongTarget,
    EventDeciding,
    MarketsMissing,
    // pools
    UnknownPool,
    UnsupportedPair,
    DifferentScenarios,
    NotVerseToken,
    NoSpotPool,
    PoolNotInitialized,
    TooLittleReceived,
    TooLittleLiquidity,
    NoPosition,
    ScenarioHalted,
    PoolError,
    // orders and router
    OrderTooSmall,
    OrderValueTooSmall,
    ExpiryInPast,
    TooManyOpenOrders,
    OrderNotOpen,
    AmountExceedsRemaining,
    OrderExpired,
    StaleOrder,
    PriceBeyondLimit,
    BookFull,
    BadSellMask,
    TooManyFills,
    BadPlan,
    PlanOrderMismatch,
    InsufficientOutput,
    InsufficientDeposit,
    // lending
    NotCollateral,
    TooManyCollateralTokens,
    InsufficientCollateral,
    InsufficientSupply,
    InsufficientLiquidity,
    InsufficientRepayment,
    InsufficientInsurance,
    UtilizationCap,
    BorrowCapExceeded,
    BelowMinLoan,
    DustDebtLeft,
    Unhealthy,
    NotLiquidatable,
    AboveCloseFactor,
    LiquidationTooSmall,
    PriceUnavailable,
    MarketFrozen,
    MarketNotFrozen,
    MarketWipedOut,
    InsuranceLocked,
    NoDebt,
    StillCollateralized,
    MinOutRequired,
    MinOutWithoutCash,
    CashOutBelowMin,
    CashOutUnpricesWorld,
    InvalidTierConfig,
    InvalidLiquidationBonus,
    InvalidLendingParams,
    LltvDecreaseWithDebt,
    PriceConfigLocked,
    BadPriceConfig,
    // reference price
    ReferenceMissing,
    ReferenceNotConfigured,
    ReferenceStale,
    ReferenceDeviation,
    ReferenceGuard,
    ImpliedSpotUnknown,
    BadReference,
    BadReferenceConfig,
    PriceOutOfRange,
    BadPythAccount,
    NotReferenceReporter,
    // root LP and seed vaults
    TooFewShares,
    NoDeposits,
    SeedLocked,
    NotSeeded,
    WithdrawExceedsAvailable,
    DepositTooSmall,
    // catalogue
    BadMarketParams,
    BadCategory,
    BadTerms,
    BadDates,
    DeadlineTooSoon,
    UnknownProposal,
    ProposalExists,
    ProposalClosed,
    ProposalAlreadyOpen,
    NotApproved,
    TooManyActiveProposals,
    TooManyPledges,
    TooManyProposals,
    PledgeTooSmall,
    InsufficientPledge,
    NoPledge,
    HasPledges,
    GoalNotReached,
    NoticePeriod,
    MarketExists,
    NotListed,
    DuplicateListed,
    EventResolved,
    ReferenceDiverges,
    ExternalDisagrees,
    AnchorsDisagree,
    NoReferenceMarket,
    TooThin,
    SeedDepthFloor,
    DepositRequired,
    NotOpen,
    AlreadyOpen,
    ReferenceUnavailable,
    AccountNotEmpty,
    BookNotLoaded,
    BadAccountData,
}

/// A protocol failure: the code and, if any, the NEAR-style detail.
#[derive(Clone, Debug)]
pub struct Fail {
    pub code: MvError,
    pub detail: Option<String>,
}

impl Fail {
    pub fn new(code: MvError) -> Self {
        Self { code, detail: None }
    }

    pub fn with(code: MvError, detail: String) -> Self {
        Self {
            code,
            detail: Some(detail),
        }
    }

    /// The message NEAR would have panicked with: the detail, else the code's name.
    pub fn message(&self) -> String {
        self.detail
            .clone()
            .unwrap_or_else(|| format!("{:?}", self.code))
    }
}

impl From<MvError> for Fail {
    fn from(code: MvError) -> Self {
        Fail::new(code)
    }
}

impl From<Fail> for anchor_lang::error::Error {
    fn from(f: Fail) -> Self {
        if let Some(detail) = &f.detail {
            msg!("Error: {}", detail);
        }
        f.code.into()
    }
}

/// The result the protocol logic returns.
pub type R<T> = core::result::Result<T, Fail>;

/// `fail!(Code)` or `fail!(Code, "fmt", args..)`: return early with a [`Fail`].
#[macro_export]
macro_rules! fail {
    ($code:ident) => {
        return Err($crate::error::Fail::new($crate::error::MvError::$code).into())
    };
    ($code:ident, $($arg:tt)+) => {
        return Err($crate::error::Fail::with($crate::error::MvError::$code, format!($($arg)+)).into())
    };
}

/// A [`Fail`] as a value, for closures and `ok_or_else`.
pub fn err(code: MvError, detail: String) -> Fail {
    Fail::with(code, detail)
}

pub fn add(a: u128, b: u128) -> R<u128> {
    a.checked_add(b)
        .ok_or_else(|| Fail::new(MvError::ArithmeticOverflow))
}

pub fn sub(a: u128, b: u128) -> R<u128> {
    a.checked_sub(b)
        .ok_or_else(|| Fail::new(MvError::ArithmeticUnderflow))
}

pub fn mul(a: u128, b: u128) -> R<u128> {
    a.checked_mul(b)
        .ok_or_else(|| Fail::new(MvError::ArithmeticOverflow))
}
