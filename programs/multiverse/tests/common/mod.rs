//! LiteSVM harness: the built program (`target/deploy/multiverse.so`), two test mints and helpers to send
//! instructions with the 256 KiB heap frame and to read accounts back.

#![allow(dead_code)]

pub mod catalog;

use anchor_lang::prelude::{AccountMeta, Clock, Pubkey};
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::{AccountDeserialize, InstructionData, ToAccountMetas};
use litesvm::types::{FailedTransactionMetadata, TransactionMetadata};
use litesvm::LiteSVM;
use litesvm_token::{CreateAssociatedTokenAccount, CreateMint, MintTo};
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;

use multiverse::state::*;

pub const WAD: u128 = 1_000_000_000_000_000_000;
pub const SOL_DECIMALS: u8 = 9;
pub const USDC_DECIMALS: u8 = 6;
pub const COMPUTE_BUDGET: Pubkey = Pubkey::from_str_const("ComputeBudget111111111111111111111111111111");
pub const TOKEN_PROGRAM: Pubkey = Pubkey::from_str_const("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const SYSTEM_PROGRAM: Pubkey = Pubkey::from_str_const("11111111111111111111111111111111");

pub fn pda(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &multiverse::ID).0
}

pub fn config_pda() -> Pubkey {
    pda(&[CONFIG_SEED])
}
pub fn vault_pda(mint: &Pubkey) -> Pubkey {
    pda(&[VAULT_SEED, mint.as_ref()])
}
pub fn user_pda(owner: &Pubkey) -> Pubkey {
    pda(&[USER_SEED, owner.as_ref()])
}
pub fn event_pda(id: u64) -> Pubkey {
    pda(&[EVENT_SEED, &id.to_le_bytes()])
}
pub fn market_pda(id: u64) -> Pubkey {
    pda(&[MARKET_SEED, &id.to_le_bytes()])
}
pub fn pool_pda(id: u64) -> Pubkey {
    pda(&[POOL_SEED, &id.to_le_bytes()])
}
pub fn position_pda(pool: u64, owner: &Pubkey) -> Pubkey {
    pda(&[POSITION_SEED, &pool.to_le_bytes(), owner.as_ref()])
}
pub fn ledger_pda(market: u64, owner: &Pubkey) -> Pubkey {
    pda(&[LEDGER_SEED, &market.to_le_bytes(), owner.as_ref()])
}
pub fn book_pda(market: u64, mask: u8) -> Pubkey {
    pda(&[BOOK_SEED, &market.to_le_bytes(), &[mask]])
}
pub fn loan_pda(market: u64, tier: u8, owner: &Pubkey) -> Pubkey {
    pda(&[LOAN_SEED, &market.to_le_bytes(), &[tier], owner.as_ref()])
}
pub fn deposit_pda(market: u64, tier: u8, owner: &Pubkey) -> Pubkey {
    pda(&[DEPOSIT_SEED, &market.to_le_bytes(), &[tier], owner.as_ref()])
}
pub fn root_pda(market: u64, owner: &Pubkey) -> Pubkey {
    pda(&[ROOT_SEED, &market.to_le_bytes(), owner.as_ref()])
}

pub fn ix(accounts: impl ToAccountMetas, data: impl InstructionData) -> Instruction {
    Instruction {
        program_id: multiverse::ID,
        accounts: accounts.to_account_metas(None),
        data: data.data(),
    }
}

pub fn with_remaining(mut i: Instruction, keys: &[Pubkey]) -> Instruction {
    i.accounts
        .extend(keys.iter().map(|k| AccountMeta::new(*k, false)));
    i
}

fn heap_frame() -> Instruction {
    let mut data = vec![1u8];
    data.extend_from_slice(&(256u32 * 1024).to_le_bytes());
    Instruction {
        program_id: COMPUTE_BUDGET,
        accounts: vec![],
        data,
    }
}

fn cu_limit() -> Instruction {
    let mut data = vec![2u8];
    data.extend_from_slice(&1_400_000u32.to_le_bytes());
    Instruction {
        program_id: COMPUTE_BUDGET,
        accounts: vec![],
        data,
    }
}

pub struct Env {
    pub svm: LiteSVM,
    pub admin: Keypair,
    pub sol_mint: Pubkey,
    pub usdc_mint: Pubkey,
}

impl Env {
    pub fn new() -> Self {
        let mut svm = LiteSVM::new();
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/deploy/multiverse.so"))
            .expect("run `anchor build` first");
        svm.add_program(multiverse::ID, &bytes).unwrap();
        let admin = Keypair::new();
        svm.airdrop(&admin.pubkey(), 1_000_000_000_000).unwrap();
        let sol_mint = CreateMint::new(&mut svm, &admin).decimals(SOL_DECIMALS).send().unwrap();
        let usdc_mint = CreateMint::new(&mut svm, &admin).decimals(USDC_DECIMALS).send().unwrap();
        let mut env = Self {
            svm,
            admin,
            sol_mint,
            usdc_mint,
        };
        env.set_time(1_800_000_000);
        let admin = env.admin.insecure_clone();
        let i = ix(
            multiverse::accounts::Initialize {
                config: config_pda(),
                sol_mint,
                usdc_mint,
                sol_vault: vault_pda(&sol_mint),
                usdc_vault: vault_pda(&usdc_mint),
                owner: admin.pubkey(),
                token_program: TOKEN_PROGRAM,
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::Initialize {
                dispute_window_sec: 3_600,
            },
        );
        env.ok(&[i], &[&admin]);
        env
    }

    pub fn now(&self) -> u64 {
        self.svm.get_sysvar::<Clock>().unix_timestamp as u64
    }

    pub fn set_time(&mut self, t: u64) {
        let mut c: Clock = self.svm.get_sysvar();
        c.unix_timestamp = t as i64;
        c.slot += 1;
        self.svm.set_sysvar(&c);
    }

    pub fn warp(&mut self, secs: u64) {
        let t = self.now() + secs;
        self.set_time(t);
    }

    pub fn send(&mut self, ixs: &[Instruction], signers: &[&Keypair]) -> Result<TransactionMetadata, FailedTransactionMetadata> {
        let mut all = vec![heap_frame(), cu_limit()];
        all.extend_from_slice(ixs);
        self.svm.expire_blockhash();
        let tx = Transaction::new_signed_with_payer(&all, Some(&signers[0].pubkey()), signers, self.svm.latest_blockhash());
        self.svm.send_transaction(tx)
    }

    #[track_caller]
    pub fn ok(&mut self, ixs: &[Instruction], signers: &[&Keypair]) -> TransactionMetadata {
        match self.send(ixs, signers) {
            Ok(m) => m,
            Err(e) => panic!("transaction failed: {:?}\n{}", e.err, e.meta.logs.join("\n")),
        }
    }

    /// Expects a failure whose logs contain `needle` (the NEAR-style detail).
    #[track_caller]
    pub fn fails(&mut self, ixs: &[Instruction], signers: &[&Keypair], needle: &str) {
        match self.send(ixs, signers) {
            Ok(m) => panic!("expected failure {needle}, got success\n{}", m.logs.join("\n")),
            Err(e) => {
                let logs = e.meta.logs.join("\n");
                assert!(logs.contains(needle), "expected {needle} in logs:\n{logs}");
            }
        }
    }

    pub fn get<T: AccountDeserialize>(&self, key: &Pubkey) -> T {
        let acc = self.svm.get_account(key).unwrap_or_else(|| panic!("no account {key}"));
        T::try_deserialize(&mut &acc.data[..]).unwrap()
    }

    pub fn exists(&self, key: &Pubkey) -> bool {
        self.svm.get_account(key).is_some_and(|a| a.lamports > 0)
    }

    pub fn config(&self) -> Config {
        self.get(&config_pda())
    }

    pub fn market(&self, id: u64) -> Market {
        self.get(&market_pda(id))
    }

    pub fn pool(&self, id: u64) -> Pool {
        self.get(&pool_pda(id))
    }

    pub fn ledger(&self, market: u64, owner: &Pubkey) -> Ledger {
        self.get(&ledger_pda(market, owner))
    }

    pub fn user(&self, owner: &Pubkey) -> UserAccount {
        self.get(&user_pda(owner))
    }

    pub fn token_balance(&self, ata: &Pubkey) -> u64 {
        let acc = self.svm.get_account(ata).unwrap();
        u64::from_le_bytes(acc.data[64..72].try_into().unwrap())
    }

    /// A funded user with an open user record and wallet token accounts holding `sol` and `usdc` whole tokens.
    pub fn user_with(&mut self, sol: u64, usdc: u64) -> User {
        let kp = Keypair::new();
        self.svm.airdrop(&kp.pubkey(), 100_000_000_000).unwrap();
        let admin = self.admin.insecure_clone();
        let (sol_mint, usdc_mint) = (self.sol_mint, self.usdc_mint);
        let sol_ata = CreateAssociatedTokenAccount::new(&mut self.svm, &kp, &sol_mint).owner(&kp.pubkey()).send().unwrap();
        let usdc_ata = CreateAssociatedTokenAccount::new(&mut self.svm, &kp, &usdc_mint).owner(&kp.pubkey()).send().unwrap();
        MintTo::new(&mut self.svm, &admin, &sol_mint, &sol_ata, sol * 10u64.pow(SOL_DECIMALS as u32)).send().unwrap();
        MintTo::new(&mut self.svm, &admin, &usdc_mint, &usdc_ata, usdc * 10u64.pow(USDC_DECIMALS as u32)).send().unwrap();
        let i = ix(
            multiverse::accounts::OpenUser {
                user: user_pda(&kp.pubkey()),
                owner: kp.pubkey(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::OpenUser {},
        );
        self.ok(&[i], &[&kp]);
        User { kp, sol_ata, usdc_ata }
    }

    /// The admin as a user (owner of pools and markets).
    pub fn admin_user(&mut self, sol: u64, usdc: u64) -> User {
        let kp = self.admin.insecure_clone();
        let admin = self.admin.insecure_clone();
        let (sol_mint, usdc_mint) = (self.sol_mint, self.usdc_mint);
        let sol_ata = CreateAssociatedTokenAccount::new(&mut self.svm, &kp, &sol_mint).owner(&kp.pubkey()).send().unwrap();
        let usdc_ata = CreateAssociatedTokenAccount::new(&mut self.svm, &kp, &usdc_mint).owner(&kp.pubkey()).send().unwrap();
        MintTo::new(&mut self.svm, &admin, &sol_mint, &sol_ata, sol * 10u64.pow(SOL_DECIMALS as u32)).send().unwrap();
        MintTo::new(&mut self.svm, &admin, &usdc_mint, &usdc_ata, usdc * 10u64.pow(USDC_DECIMALS as u32)).send().unwrap();
        let i = ix(
            multiverse::accounts::OpenUser {
                user: user_pda(&kp.pubkey()),
                owner: kp.pubkey(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::OpenUser {},
        );
        self.ok(&[i], &[&kp]);
        User { kp, sol_ata, usdc_ata }
    }

    // instruction builders --------------------------------------------------------------------------------

    pub fn deposit_ix(&self, u: &User, asset: Asset, raw: u64) -> Instruction {
        let (from, mint) = match asset {
            Asset::Sol => (u.sol_ata, self.sol_mint),
            Asset::Usdc => (u.usdc_ata, self.usdc_mint),
        };
        ix(
            multiverse::accounts::DepositReal {
                config: config_pda(),
                user: user_pda(&u.pk()),
                from,
                vault: vault_pda(&mint),
                owner: u.pk(),
                token_program: TOKEN_PROGRAM,
            },
            multiverse::instruction::Deposit { raw },
        )
    }

    pub fn withdraw_ix(&self, u: &User, asset: Asset, amount: Option<u128>) -> Instruction {
        let (to, mint) = match asset {
            Asset::Sol => (u.sol_ata, self.sol_mint),
            Asset::Usdc => (u.usdc_ata, self.usdc_mint),
        };
        ix(
            multiverse::accounts::WithdrawReal {
                config: config_pda(),
                user: user_pda(&u.pk()),
                to,
                vault: vault_pda(&mint),
                owner: u.pk(),
                token_program: TOKEN_PROGRAM,
            },
            multiverse::instruction::Withdraw { amount },
        )
    }

    pub fn deposit(&mut self, u: &User, sol: u64, usdc: u64) {
        let mut ixs = vec![];
        if sol > 0 {
            ixs.push(self.deposit_ix(u, Asset::Sol, sol * 10u64.pow(SOL_DECIMALS as u32)));
        }
        if usdc > 0 {
            ixs.push(self.deposit_ix(u, Asset::Usdc, usdc * 10u64.pow(USDC_DECIMALS as u32)));
        }
        let kp = u.kp.insecure_clone();
        self.ok(&ixs, &[&kp]);
    }

    pub fn create_event(&mut self, question: &str) -> u64 {
        let id = self.config().event_count + 1;
        let admin = self.admin.insecure_clone();
        let i = ix(
            multiverse::accounts::CreateEvent {
                config: config_pda(),
                event: event_pda(id),
                owner: admin.pubkey(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::CreateEvent {
                question: question.to_string(),
                outcome_names: vec!["No".into(), "Yes".into()],
                rule: "Resolves by the stated source.".into(),
                deadline_sec: self.now() + 86_400 * 30,
                source: "https://example.org".into(),
                category: 0,
            },
        );
        self.ok(&[i], &[&admin]);
        id
    }

    pub fn create_market(&mut self, events: &[u64]) -> u64 {
        let id = self.config().market_count + 1;
        let admin = self.admin.insecure_clone();
        let i = ix(
            multiverse::accounts::CreateMarket {
                config: config_pda(),
                market: market_pda(id),
                owner: admin.pubkey(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::CreateMarket {},
        );
        let keys: Vec<Pubkey> = events.iter().map(|e| event_pda(*e)).collect();
        self.ok(&[with_remaining(i, &keys)], &[&admin]);
        id
    }

    pub fn open_ledger(&mut self, u: &User, market: u64) {
        let i = ix(
            multiverse::accounts::OpenLedger {
                ledger: ledger_pda(market, &u.pk()),
                market: market_pda(market),
                payer: u.pk(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::OpenLedger {
                market_id: market,
                owner: u.pk(),
            },
        );
        let kp = u.kp.insecure_clone();
        self.ok(&[i], &[&kp]);
    }

    pub fn verse_accounts(&self, u: &User, market: u64) -> multiverse::accounts::Verse {
        multiverse::accounts::Verse {
            config: config_pda(),
            market: market_pda(market),
            user: user_pda(&u.pk()),
            ledger: ledger_pda(market, &u.pk()),
            owner: u.pk(),
        }
    }

    pub fn split_ix(&self, u: &User, market: u64, asset: Asset, from: u8, to: &[u8], amount: u128) -> Instruction {
        ix(
            self.verse_accounts(u, market),
            multiverse::instruction::Split {
                asset,
                from_mask: from,
                to_masks: to.to_vec(),
                amount,
            },
        )
    }

    pub fn split(&mut self, u: &User, market: u64, asset: Asset, from: u8, to: &[u8], amount: u128) {
        let i = self.split_ix(u, market, asset, from, to, amount);
        let kp = u.kp.insecure_clone();
        self.ok(&[i], &[&kp]);
    }

    /// Owner: a pool seeded from the admin's ledger. Returns its id.
    pub fn create_pool(&mut self, market: u64, kind: PoolKind, amount0: u128, amount1: u128) -> u64 {
        let id = self.config().pool_count + 1;
        let admin = self.admin.insecure_clone();
        let spot = kind == PoolKind::Spot;
        let i = ix(
            multiverse::accounts::CreatePool {
                config: config_pda(),
                market: (!spot).then(|| market_pda(market)),
                pool: pool_pda(id),
                position: position_pda(id, &admin.pubkey()),
                user: user_pda(&admin.pubkey()),
                ledger: (!spot).then(|| ledger_pda(market, &admin.pubkey())),
                owner: admin.pubkey(),
                system_program: SYSTEM_PROGRAM,
            },
            multiverse::instruction::CreatePool { kind, amount0, amount1 },
        );
        self.ok(&[i], &[&admin]);
        id
    }

    pub fn swap_ix(&self, u: &User, pool: &Pool, zero_for_one: bool, amount_in: u128, min_out: u128) -> Instruction {
        let spot = pool.is_spot();
        ix(
            multiverse::accounts::Swap {
                config: config_pda(),
                market: (!spot).then(|| market_pda(pool.market_id)),
                pool: pool_pda(pool.id),
                user: user_pda(&u.pk()),
                ledger: (!spot).then(|| ledger_pda(pool.market_id, &u.pk())),
                owner: u.pk(),
            },
            multiverse::instruction::Swap {
                zero_for_one,
                amount_in,
                min_out,
            },
        )
    }

    pub fn pool_keys(&self, market: u64) -> Vec<Pubkey> {
        self.market(market).pool_ids.iter().map(|id| pool_pda(*id)).collect()
    }

    /// Invariant 1: in every possible world the supply covering it equals the reserves.
    #[track_caller]
    pub fn check_backing(&self, market: u64) {
        let m = self.market(market);
        for asset in Asset::ALL {
            for w in 0..m.world_count {
                if m.possible & (1 << w) != 0 {
                    assert_eq!(
                        m.world_supply[asset.index()][usize::from(w)],
                        m.reserves[asset.index()],
                        "backing of {asset} in world {w}"
                    );
                }
            }
        }
    }
}

pub struct User {
    pub kp: Keypair,
    pub sol_ata: Pubkey,
    pub usdc_ata: Pubkey,
}

impl User {
    pub fn pk(&self) -> Pubkey {
        self.kp.pubkey()
    }
}
