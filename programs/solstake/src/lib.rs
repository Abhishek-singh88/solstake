use anchor_lang::prelude::*;
use anchor_lang::system_program;

declare_id!("DavPb8xssP9AcbaJkQRBFnU132oX1t5nevLxqJXQpCAJ");

#[program]
pub mod solstake {
    use super::*;

    pub fn initialize_pool(ctx: Context<InitializePool>) -> Result<()> {
        let pool = &mut ctx.accounts.pool;
        pool.total_staked = 0;
        pool.interest_rate = 500; // 5% APY in basis points
        msg!("Pool initialized with 5% APY");
        Ok(())
    }

    pub fn stake_sol(ctx: Context<StakeSol>, amount: u64) -> Result<()> {
        let user_stake = &mut ctx.accounts.user_stake;
        let pool = &mut ctx.accounts.pool;
        let clock = Clock::get()?;

        system_program::transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                system_program::Transfer {
                    from: ctx.accounts.user.to_account_info(),
                    to: ctx.accounts.vault.to_account_info(),
                },
            ),
            amount,
        )?;

        user_stake.user = ctx.accounts.user.key();
        user_stake.amount_staked = amount; // Start with the staked amount, not add to it
        user_stake.stake_time = clock.unix_timestamp;
        pool.total_staked += amount;

        msg!("Staked {} SOL", amount as f64 / 1_000_000_000.0);
        Ok(())
    }

    pub fn stake_more_sol(ctx: Context<StakeMoreSol>, amount: u64) -> Result<()> {
        let user_stake = &mut ctx.accounts.user_stake;
        let pool = &mut ctx.accounts.pool;
        let clock = Clock::get()?;

        // Calculate existing interest before adding more stake
        let time_staked = clock.unix_timestamp - user_stake.stake_time;
        let interest_earned = calculate_simple_interest(
            user_stake.amount_staked,
            pool.interest_rate,
            time_staked as u64,
        );

        system_program::transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                system_program::Transfer {
                    from: ctx.accounts.user.to_account_info(),
                    to: ctx.accounts.vault.to_account_info(),
                },
            ),
            amount,
        )?;

        // Add interest to existing stake, then add new amount
        user_stake.amount_staked = user_stake.amount_staked + interest_earned + amount;
        user_stake.stake_time = clock.unix_timestamp; // Reset stake time
        pool.total_staked += amount;

        msg!("Added {} SOL to stake (with {} interest)", 
             amount as f64 / 1_000_000_000.0,
             interest_earned as f64 / 1_000_000_000.0);
        Ok(())
    }

    pub fn unstake_sol(ctx: Context<UnstakeSol>, amount: u64) -> Result<()> {
        let user_stake = &mut ctx.accounts.user_stake;
        let pool = &mut ctx.accounts.pool;
        let clock = Clock::get()?;

        let time_staked = clock.unix_timestamp - user_stake.stake_time;
        let interest_earned = calculate_simple_interest(
            user_stake.amount_staked,
            pool.interest_rate,
            time_staked as u64,
        );

        let total_available = user_stake.amount_staked + interest_earned;
        require!(total_available >= amount, ErrorCode::InsufficientFunds);

        user_stake.amount_staked = total_available - amount;
        user_stake.stake_time = clock.unix_timestamp;
        pool.total_staked -= amount;

        let vault_seeds = &[b"vault".as_ref(), &[ctx.bumps.vault]];
        let vault_signer = &[&vault_seeds[..]];

        system_program::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.system_program.to_account_info(),
                system_program::Transfer {
                    from: ctx.accounts.vault.to_account_info(),
                    to: ctx.accounts.user.to_account_info(),
                },
                vault_signer,
            ),
            amount,
        )?;

        msg!("Unstaked {} SOL (including {} interest)", 
             amount as f64 / 1_000_000_000.0,
             interest_earned as f64 / 1_000_000_000.0);
        Ok(())
    }

    pub fn get_balance(ctx: Context<GetBalance>) -> Result<u64> {
        let user_stake = &ctx.accounts.user_stake;
        let pool = &ctx.accounts.pool;
        let clock = Clock::get()?;

        let time_staked = clock.unix_timestamp - user_stake.stake_time;
        let interest_earned = calculate_simple_interest(
            user_stake.amount_staked,
            pool.interest_rate,
            time_staked as u64,
        );

        Ok(user_stake.amount_staked + interest_earned)
    }

       pub fn admin_fund_vault(ctx: Context<AdminFundVault>, amount: u64) -> Result<()> {
        system_program::transfer(
            CpiContext::new(
                ctx.accounts.system_program.to_account_info(),
                system_program::Transfer {
                    from: ctx.accounts.admin.to_account_info(),
                    to: ctx.accounts.vault.to_account_info(),
                },
            ),
            amount,
        )?;

        msg!("Admin funded vault with {} SOL for interest payments", 
             amount as f64 / 1_000_000_000.0);
        Ok(())
    }
}

fn calculate_simple_interest(principal: u64, rate: u64, time_seconds: u64) -> u64 {
    let seconds_per_year = 365 * 24 * 60 * 60u64;
    principal
        .saturating_mul(rate)
        .saturating_mul(time_seconds)
        .saturating_div(10000) // Changed from 100 to 10000 for basis points
        .saturating_div(seconds_per_year)
}

#[derive(Accounts)]
pub struct StakeMoreSol<'info> {
    #[account(mut, seeds = [b"stake", user.key().as_ref()], bump)]
    pub user_stake: Account<'info, UserStake>,
    
    #[account(mut, seeds = [b"pool"], bump)]
    pub pool: Account<'info, Pool>,
    
    /// CHECK: This is a PDA vault account
    #[account(mut, seeds = [b"vault"], bump)]
    pub vault: AccountInfo<'info>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct InitializePool<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + 16, // 8 for discriminator + 16 for data
        seeds = [b"pool"],
        bump
    )]
    pub pool: Account<'info, Pool>,
    
    /// CHECK: This is a PDA vault account that will be initialized by the system program
    #[account(
        mut,
        seeds = [b"vault"],
        bump
    )]
    pub vault: AccountInfo<'info>,
    
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct StakeSol<'info> {
    #[account(
        init,
        payer = user,
        space = 8 + 32 + 8 + 8, // 8 discriminator + 32 Pubkey + 8 u64 + 8 i64 = 56 bytes
        seeds = [b"stake", user.key().as_ref()],
        bump
    )]
    pub user_stake: Account<'info, UserStake>,
    
    #[account(mut, seeds = [b"pool"], bump)]
    pub pool: Account<'info, Pool>,
    
    /// CHECK: This is a PDA vault account
    #[account(mut, seeds = [b"vault"], bump)]
    pub vault: AccountInfo<'info>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UnstakeSol<'info> {
    #[account(mut, seeds = [b"stake", user.key().as_ref()], bump)]
    pub user_stake: Account<'info, UserStake>,
    
    #[account(mut, seeds = [b"pool"], bump)]
    pub pool: Account<'info, Pool>,
    
    /// CHECK: This is a PDA vault account
    #[account(mut, seeds = [b"vault"], bump)]
    pub vault: AccountInfo<'info>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct GetBalance<'info> {
    #[account(seeds = [b"stake", user.key().as_ref()], bump)]
    pub user_stake: Account<'info, UserStake>,
    
    #[account(seeds = [b"pool"], bump)]
    pub pool: Account<'info, Pool>,
    
    pub user: Signer<'info>,
}

#[account]
pub struct Pool {
    pub total_staked: u64,
    pub interest_rate: u64,
}

#[account]
pub struct UserStake {
    pub user: Pubkey,
    pub amount_staked: u64,
    pub stake_time: i64,
}

#[derive(Accounts)]
pub struct AdminFundVault<'info> {
    /// CHECK: This is a PDA vault account
    #[account(mut, seeds = [b"vault"], bump)]
    pub vault: AccountInfo<'info>,
    
    #[account(mut)]
    pub admin: Signer<'info>, // Anyone can be "admin" for learning
    pub system_program: Program<'info, System>,
}

#[error_code]
pub enum ErrorCode {
    #[msg("Insufficient funds")]
    InsufficientFunds,
}