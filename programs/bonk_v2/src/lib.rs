use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token::{
    self, Burn, Mint, MintTo, Token, TokenAccount, Transfer,
};

declare_id!("AsymJnTDEyrVerziGEEbDtcD1DdCDmzmeXoCUUAEAJLT");

const ADMIN: Pubkey = pubkey!("5norFyEWJh2waUXa1tjxnixHxFvgYFBRabzBexdcYbj7");

const TOKEN_DECIMALS: u8 = 5;

const DAY: i64 = 86_400;
const INITIAL_DAYS: i64 = 180;
const EXTENSION_DAYS: i64 = 30;

// All allocation amounts use 5 decimal places.
const TOTAL_SUPPLY: u64 = 10_000_000_000_000_000_000;

const MIGRATION_ALLOCATION: u64 = 3_500_000_000_000_000_000;
const ICO_ALLOCATION: u64 = 2_000_000_000_000_000_000;
const DEX_ALLOCATION: u64 = 3_000_000_000_000_000_000;
const MARKETING_ALLOCATION: u64 = 500_000_000_000_000_000;
const COMMUNITY_ALLOCATION: u64 = 400_000_000_000_000_000;
const DEVELOPMENT_ALLOCATION: u64 = 300_000_000_000_000_000;
const TREASURY_ALLOCATION: u64 = 300_000_000_000_000_000;

#[program]
pub mod bonk_v2 {
    use super::*;

    // --------------------------------------------------
    // INITIALIZE BONK V2 TOKEN
    // --------------------------------------------------

    pub fn initialize_token(ctx: Context<InitializeToken>) -> Result<()> {
        require_keys_eq!(
            ctx.accounts.authority.key(),
            ADMIN,
            BonkError::Unauthorized
        );

        let state = &mut ctx.accounts.token_state;

        state.authority = ctx.accounts.authority.key();
        state.mint = ctx.accounts.mint.key();

        state.minted_total = 0;

        state.minted_migration = 0;
        state.minted_ico = 0;
        state.minted_dex = 0;
        state.minted_marketing = 0;
        state.minted_community = 0;
        state.minted_development = 0;
        state.minted_treasury = 0;

        state.bump = ctx.bumps.token_state;
        state.mint_authority_bump = ctx.bumps.mint_authority;

        emit!(TokenInitialized {
            mint: ctx.accounts.mint.key(),
            total_supply: TOTAL_SUPPLY,
            decimals: TOKEN_DECIMALS,
        });

        Ok(())
    }

    // --------------------------------------------------
    // MINT ALLOCATION
    // --------------------------------------------------

    pub fn mint_allocation(
        ctx: Context<MintAllocation>,
        allocation: Allocation,
        amount: u64,
    ) -> Result<()> {
        require_keys_eq!(
            ctx.accounts.authority.key(),
            ADMIN,
            BonkError::Unauthorized
        );

        require!(amount > 0, BonkError::ZeroAmount);

        require!(
            ctx.accounts.migration.new_mint == ctx.accounts.mint.key(),
            BonkError::InvalidMint
        );

        let state = &mut ctx.accounts.token_state;

        let next_total = state
            .minted_total
            .checked_add(amount)
            .ok_or(BonkError::Overflow)?;

        require!(
            next_total <= TOTAL_SUPPLY,
            BonkError::SupplyCapExceeded
        );

        let current_allocation = match allocation {
            Allocation::Migration => {
                require!(
                    ctx.accounts.destination.key() == ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_migration
            }
            Allocation::Ico => {
                require!(
                    ctx.accounts.destination.key() != ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_ico
            }
            Allocation::Dex => {
                require!(
                    ctx.accounts.destination.key() != ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_dex
            }
            Allocation::Marketing => {
                require!(
                    ctx.accounts.destination.key() != ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_marketing
            }
            Allocation::Community => {
                require!(
                    ctx.accounts.destination.key() != ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_community
            }
            Allocation::Development => {
                require!(
                    ctx.accounts.destination.key() != ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_development
            }
            Allocation::Treasury => {
                require!(
                    ctx.accounts.destination.key() != ctx.accounts.migration.vault,
                    BonkError::InvalidDestination
                );
                state.minted_treasury
            }
        };

        let allocation_cap = match allocation {
            Allocation::Migration => MIGRATION_ALLOCATION,
            Allocation::Ico => ICO_ALLOCATION,
            Allocation::Dex => DEX_ALLOCATION,
            Allocation::Marketing => MARKETING_ALLOCATION,
            Allocation::Community => COMMUNITY_ALLOCATION,
            Allocation::Development => DEVELOPMENT_ALLOCATION,
            Allocation::Treasury => TREASURY_ALLOCATION,
        };

        let next_allocation = current_allocation
            .checked_add(amount)
            .ok_or(BonkError::Overflow)?;

        require!(
            next_allocation <= allocation_cap,
            BonkError::AllocationExceeded
        );

        // Copy the bump before the CPI to avoid borrowing TokenState
        // while the allocation counters are being updated.
        let bump = [state.mint_authority_bump];

        let signer_seeds: &[&[u8]] = &[
            b"mint_authority",
            &bump,
        ];

        token::mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint: ctx.accounts.mint.to_account_info(),
                    to: ctx.accounts.destination.to_account_info(),
                    authority: ctx.accounts.mint_authority.to_account_info(),
                },
                &[signer_seeds],
            ),
            amount,
        )?;

        match allocation {
            Allocation::Migration => state.minted_migration = next_allocation,
            Allocation::Ico => state.minted_ico = next_allocation,
            Allocation::Dex => state.minted_dex = next_allocation,
            Allocation::Marketing => state.minted_marketing = next_allocation,
            Allocation::Community => state.minted_community = next_allocation,
            Allocation::Development => state.minted_development = next_allocation,
            Allocation::Treasury => state.minted_treasury = next_allocation,
        }

        state.minted_total = next_total;

        emit!(AllocationMinted {
            allocation,
            destination: ctx.accounts.destination.key(),
            amount,
            total_minted: next_total,
        });

        Ok(())
    }

    // --------------------------------------------------
    // INITIALIZE MIGRATION
    // --------------------------------------------------

    pub fn initialize_migration(
        ctx: Context<InitializeMigration>,
        start_time: i64,
    ) -> Result<()> {
        require_keys_eq!(
            ctx.accounts.authority.key(),
            ADMIN,
            BonkError::Unauthorized
        );

        require!(
            ctx.accounts.legacy_mint.key()
                != ctx.accounts.new_mint.key(),
            BonkError::InvalidMint
        );

        require!(
            ctx.accounts.legacy_mint.decimals
                == ctx.accounts.new_mint.decimals,
            BonkError::DecimalsMismatch
        );

        require!(
            ctx.accounts.new_mint.decimals == TOKEN_DECIMALS,
            BonkError::InvalidDecimals
        );

        require!(
            start_time >= Clock::get()?.unix_timestamp,
            BonkError::InvalidStart
        );

        let migration = &mut ctx.accounts.migration;

        migration.authority = ctx.accounts.authority.key();
        migration.legacy_mint = ctx.accounts.legacy_mint.key();
        migration.new_mint = ctx.accounts.new_mint.key();
        migration.vault = ctx.accounts.vault.key();
        migration.treasury = ctx.accounts.treasury.key();

        migration.start_time = start_time;

        migration.deadline = start_time
            .checked_add(INITIAL_DAYS * DAY)
            .ok_or(BonkError::Overflow)?;

        migration.migrated = 0;
        migration.unclaimed_transferred = 0;

        migration.active = true;
        migration.finalized = false;
        migration.extended = false;

        migration.bump = ctx.bumps.migration;
        migration.authority_bump = ctx.bumps.migration_authority;

        Ok(())
    }

    // --------------------------------------------------
    // MIGRATE OLD TOKENS TO NEW TOKENS
    // --------------------------------------------------

    pub fn migrate(ctx: Context<Migrate>, amount: u64) -> Result<()> {
        require!(amount > 0, BonkError::ZeroAmount);

        let now = Clock::get()?.unix_timestamp;
        let migration = &ctx.accounts.migration;

        require!(
            migration.active && !migration.finalized,
            BonkError::Closed
        );

        require!(now >= migration.start_time, BonkError::NotStarted);
        require!(now <= migration.deadline, BonkError::Expired);

        require!(
            ctx.accounts.vault.amount >= amount,
            BonkError::ReserveLow
        );

        let next_total = migration
            .migrated
            .checked_add(amount)
            .ok_or(BonkError::Overflow)?;

        require!(
            next_total <= MIGRATION_ALLOCATION,
            BonkError::MigrationCapExceeded
        );

        let authority_bump = [migration.authority_bump];

        let signer_seeds: &[&[u8]] = &[
            b"migration_authority",
            &authority_bump,
        ];

        token::burn(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Burn {
                    mint: ctx.accounts.legacy_mint.to_account_info(),
                    from: ctx.accounts.user_legacy.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            amount,
        )?;

        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.vault.to_account_info(),
                    to: ctx.accounts.user_new.to_account_info(),
                    authority: ctx.accounts.migration_authority.to_account_info(),
                },
                &[signer_seeds],
            ),
            amount,
        )?;

        let migration = &mut ctx.accounts.migration;

        migration.migrated = next_total;

        emit!(MigrationCompleted {
            user: ctx.accounts.user.key(),
            amount,
            total_migrated: migration.migrated,
        });

        Ok(())
    }

    // --------------------------------------------------
    // EXTEND MIGRATION
    // --------------------------------------------------

    pub fn extend_migration(ctx: Context<ManageMigration>) -> Result<()> {
        let migration = &mut ctx.accounts.migration;

        require!(
            migration.active && !migration.finalized,
            BonkError::Closed
        );

        require!(
            !migration.extended,
            BonkError::AlreadyExtended
        );

        require!(
            Clock::get()?.unix_timestamp <= migration.deadline,
            BonkError::Expired
        );

        migration.deadline = migration
            .deadline
            .checked_add(EXTENSION_DAYS * DAY)
            .ok_or(BonkError::Overflow)?;

        migration.extended = true;

        emit!(MigrationExtended {
            deadline: migration.deadline,
        });

        Ok(())
    }

    // --------------------------------------------------
    // FINALIZE MIGRATION
    // --------------------------------------------------

    pub fn finalize_migration(ctx: Context<FinalizeMigration>) -> Result<()> {
        let now = Clock::get()?.unix_timestamp;
        let migration = &ctx.accounts.migration;

        require!(
            migration.active && !migration.finalized,
            BonkError::Closed
        );

        require!(
            now > migration.deadline,
            BonkError::NotExpired
        );

        let remaining = ctx.accounts.vault.amount;

        if remaining > 0 {
            let authority_bump = [migration.authority_bump];

            let signer_seeds: &[&[u8]] = &[
                b"migration_authority",
                &authority_bump,
            ];

            token::transfer(
                CpiContext::new_with_signer(
                    ctx.accounts.token_program.to_account_info(),
                    Transfer {
                        from: ctx.accounts.vault.to_account_info(),
                        to: ctx.accounts.treasury_tokens.to_account_info(),
                        authority: ctx.accounts.migration_authority.to_account_info(),
                    },
                    &[signer_seeds],
                ),
                remaining,
            )?;
        }

        let migration = &mut ctx.accounts.migration;

        migration.active = false;
        migration.finalized = true;
        migration.unclaimed_transferred = remaining;

        emit!(MigrationFinalized {
            unclaimed_transferred: remaining,
        });

        Ok(())
    }
}

// ==================================================
// TOKEN INITIALIZATION ACCOUNTS
// ==================================================

#[derive(Accounts)]
pub struct InitializeToken<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    /// CHECK: Program-derived mint authority.
    #[account(
        seeds = [b"mint_authority"],
        bump
    )]
    pub mint_authority: UncheckedAccount<'info>,

    #[account(
        init,
        payer = authority,
        mint::decimals = TOKEN_DECIMALS,
        mint::authority = mint_authority
    )]
    pub mint: Account<'info, Mint>,

    #[account(
        init,
        payer = authority,
        space = 8 + TokenState::INIT_SPACE,
        seeds = [b"token_state"],
        bump
    )]
    pub token_state: Account<'info, TokenState>,

    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

// ==================================================
// MINT ALLOCATION ACCOUNTS
// ==================================================

#[derive(Accounts)]
pub struct MintAllocation<'info> {
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"token_state"],
        bump = token_state.bump,
        has_one = authority,
        has_one = mint
    )]
    pub token_state: Account<'info, TokenState>,

    #[account(mut)]
    pub mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = destination.mint == mint.key()
    )]
    pub destination: Account<'info, TokenAccount>,

    #[account(
        seeds = [b"mint_authority"],
        bump = token_state.mint_authority_bump
    )]
    /// CHECK: Validated using PDA seeds.
    pub mint_authority: UncheckedAccount<'info>,

    #[account(
        seeds = [b"migration"],
        bump = migration.bump,
        has_one = new_mint
    )]
    pub migration: Account<'info, MigrationState>,

    /// CHECK: Used to validate the migration mint relationship.
    #[account(
        address = mint.key()
    )]
    pub new_mint: Account<'info, Mint>,

    pub token_program: Program<'info, Token>,
}

// ==================================================
// INITIALIZE MIGRATION ACCOUNTS
// ==================================================

#[derive(Accounts)]
pub struct InitializeMigration<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    /// CHECK: Treasury address stored during initialization.
    pub treasury: UncheckedAccount<'info>,

    pub legacy_mint: Account<'info, Mint>,
    pub new_mint: Account<'info, Mint>,

    #[account(
        seeds = [b"token_state"],
        bump = token_state.bump,
        constraint = token_state.mint == new_mint.key()
    )]
    pub token_state: Account<'info, TokenState>,

    #[account(
        init,
        payer = authority,
        space = 8 + MigrationState::INIT_SPACE,
        seeds = [b"migration"],
        bump
    )]
    pub migration: Account<'info, MigrationState>,

    /// CHECK: PDA controlling the migration reserve.
    #[account(
        seeds = [b"migration_authority"],
        bump
    )]
    pub migration_authority: UncheckedAccount<'info>,

    #[account(
        init,
        payer = authority,
        associated_token::mint = new_mint,
        associated_token::authority = migration_authority
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

// ==================================================
// MIGRATION ACCOUNTS
// ==================================================

#[derive(Accounts)]
pub struct Migrate<'info> {
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"migration"],
        bump = migration.bump,
        has_one = legacy_mint,
        has_one = new_mint,
        has_one = vault
    )]
    pub migration: Account<'info, MigrationState>,

    pub legacy_mint: Account<'info, Mint>,
    pub new_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = user_legacy.owner == user.key(),
        constraint = user_legacy.mint == legacy_mint.key()
    )]
    pub user_legacy: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_new.owner == user.key(),
        constraint = user_new.mint == new_mint.key()
    )]
    pub user_new: Account<'info, TokenAccount>,

    /// CHECK: Validated using PDA seeds and stored bump.
    #[account(
        seeds = [b"migration_authority"],
        bump = migration.authority_bump
    )]
    pub migration_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        address = migration.vault,
        constraint = vault.owner == migration_authority.key(),
        constraint = vault.mint == new_mint.key()
    )]
    pub vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

// ==================================================
// EXTEND MIGRATION ACCOUNTS
// ==================================================

#[derive(Accounts)]
pub struct ManageMigration<'info> {
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"migration"],
        bump = migration.bump,
        has_one = authority
    )]
    pub migration: Account<'info, MigrationState>,
}

// ==================================================
// FINALIZE MIGRATION ACCOUNTS
// ==================================================

#[derive(Accounts)]
pub struct FinalizeMigration<'info> {
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [b"migration"],
        bump = migration.bump,
        has_one = authority,
        has_one = new_mint,
        has_one = vault,
        has_one = treasury
    )]
    pub migration: Account<'info, MigrationState>,

    pub new_mint: Account<'info, Mint>,

    /// CHECK: Must match the treasury stored in migration state.
    pub treasury: UncheckedAccount<'info>,

    /// CHECK: Validated using PDA seeds and stored bump.
    #[account(
        seeds = [b"migration_authority"],
        bump = migration.authority_bump
    )]
    pub migration_authority: UncheckedAccount<'info>,

    #[account(
        mut,
        address = migration.vault,
        constraint = vault.owner == migration_authority.key(),
        constraint = vault.mint == new_mint.key()
    )]
    pub vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = treasury_tokens.owner == treasury.key(),
        constraint = treasury_tokens.mint == new_mint.key()
    )]
    pub treasury_tokens: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

// ==================================================
// TOKEN STATE
// ==================================================

#[account]
#[derive(InitSpace)]
pub struct TokenState {
    pub authority: Pubkey,
    pub mint: Pubkey,

    pub minted_total: u64,

    pub minted_migration: u64,
    pub minted_ico: u64,
    pub minted_dex: u64,
    pub minted_marketing: u64,
    pub minted_community: u64,
    pub minted_development: u64,
    pub minted_treasury: u64,

    pub bump: u8,
    pub mint_authority_bump: u8,
}

// ==================================================
// MIGRATION STATE
// ==================================================

#[account]
#[derive(InitSpace)]
pub struct MigrationState {
    pub authority: Pubkey,
    pub legacy_mint: Pubkey,
    pub new_mint: Pubkey,
    pub vault: Pubkey,
    pub treasury: Pubkey,

    pub start_time: i64,
    pub deadline: i64,

    pub migrated: u64,
    pub unclaimed_transferred: u64,

    pub active: bool,
    pub finalized: bool,
    pub extended: bool,

    pub bump: u8,
    pub authority_bump: u8,
}

// ==================================================
// ALLOCATION ENUM
// ==================================================

#[derive(
    AnchorSerialize,
    AnchorDeserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
)]
pub enum Allocation {
    Migration,
    Ico,
    Dex,
    Marketing,
    Community,
    Development,
    Treasury,
}

// ==================================================
// EVENTS
// ==================================================

#[event]
pub struct TokenInitialized {
    pub mint: Pubkey,
    pub total_supply: u64,
    pub decimals: u8,
}

#[event]
pub struct AllocationMinted {
    pub allocation: Allocation,
    pub destination: Pubkey,
    pub amount: u64,
    pub total_minted: u64,
}

#[event]
pub struct MigrationCompleted {
    pub user: Pubkey,
    pub amount: u64,
    pub total_migrated: u64,
}

#[event]
pub struct MigrationExtended {
    pub deadline: i64,
}

#[event]
pub struct MigrationFinalized {
    pub unclaimed_transferred: u64,
}

// ==================================================
// ERRORS
// ==================================================

#[error_code]
pub enum BonkError {
    #[msg("Amount must be positive.")]
    ZeroAmount,

    #[msg("Migration is closed.")]
    Closed,

    #[msg("Migration has not started.")]
    NotStarted,

    #[msg("Migration deadline has passed.")]
    Expired,

    #[msg("Migration deadline has not passed.")]
    NotExpired,

    #[msg("Migration reserve is insufficient.")]
    ReserveLow,

    #[msg("Start time cannot be in the past.")]
    InvalidStart,

    #[msg("Arithmetic overflow.")]
    Overflow,

    #[msg("Unauthorized administrator.")]
    Unauthorized,

    #[msg("Legacy and new token mints must be different.")]
    InvalidMint,

    #[msg("Legacy and new token decimals must match.")]
    DecimalsMismatch,

    #[msg("Migration has already been extended.")]
    AlreadyExtended,

    #[msg("Total token supply cap exceeded.")]
    SupplyCapExceeded,

    #[msg("Allocation limit exceeded.")]
    AllocationExceeded,

    #[msg("Migration allocation limit exceeded.")]
    MigrationCapExceeded,

    #[msg("Invalid token destination account.")]
    InvalidDestination,

    #[msg("Token must have exactly five decimals.")]
    InvalidDecimals,
}