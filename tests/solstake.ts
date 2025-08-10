import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { assert } from "chai";
import { Solstake } from "../target/types/solstake";

describe("solstake", () => {
  // Configure the client to use the local cluster
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.Solstake as Program<Solstake>;
  const user = provider.wallet as anchor.Wallet;

  let poolPda: anchor.web3.PublicKey;
  let poolBump: number;
  let vaultPda: anchor.web3.PublicKey;
  let vaultBump: number;
  let userStakePda: anchor.web3.PublicKey;
  let userStakeBump: number;

  before(async () => {
    [poolPda, poolBump] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("pool")],
      program.programId
    );

    [vaultPda, vaultBump] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("vault")],
      program.programId
    );

    [userStakePda, userStakeBump] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("stake"), user.publicKey.toBuffer()],
      program.programId
    );

    // Airdrop SOL to user for testing
    await provider.connection.confirmTransaction(
      await provider.connection.requestAirdrop(
        user.publicKey,
        5 * anchor.web3.LAMPORTS_PER_SOL
      )
    );

    // Fund the vault PDA with some SOL for testing unstaking
    try {
      await provider.connection.confirmTransaction(
        await provider.connection.requestAirdrop(
          vaultPda, 
          2 * anchor.web3.LAMPORTS_PER_SOL
        )
      );
    } catch (error) {
      console.log("Vault funding failed, but this is expected initially");
    }
  });

  it("Initializes the pool", async () => {
    try {
      await program.methods
        .initializePool()
        .accounts({
          pool: poolPda,
          vault: vaultPda,
          authority: user.publicKey,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .rpc();

      const poolAccount = await program.account.pool.fetch(poolPda);
      assert.equal(poolAccount.totalStaked.toNumber(), 0);
      assert.equal(poolAccount.interestRate.toNumber(), 500);
      
      console.log("Pool initialized successfully");
    } catch (error) {
      console.error("Pool initialization failed:", error);
      throw error;
    }
  });

  it("Stakes SOL", async () => {
    const stakeAmount = 1 * anchor.web3.LAMPORTS_PER_SOL;

    try {
      const tx = await program.methods
        .stakeSol(new anchor.BN(stakeAmount))
        .accounts({
          userStake: userStakePda,
          pool: poolPda,
          vault: vaultPda,
          user: user.publicKey,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .rpc();

      console.log("Stake transaction signature:", tx);

      // Wait for the transaction to be confirmed
      await provider.connection.confirmTransaction(tx);

      const userStakeAccount = await program.account.userStake.fetch(userStakePda);
      assert.equal(userStakeAccount.amountStaked.toNumber(), stakeAmount);
      assert.equal(userStakeAccount.user.toString(), user.publicKey.toString());

      const poolAccount = await program.account.pool.fetch(poolPda);
      assert.equal(poolAccount.totalStaked.toNumber(), stakeAmount);
      
      console.log("Staking completed successfully");
      console.log("Staked amount:", userStakeAccount.amountStaked.toNumber() / anchor.web3.LAMPORTS_PER_SOL, "SOL");
    } catch (error) {
      console.error("Staking failed:", error);
      throw error;
    }
  });

  it("Gets balance (should include stake)", async () => {
    try {
      // Wait a bit to allow some time to pass for interest calculation
      await new Promise(resolve => setTimeout(resolve, 1000));

      const balance = await program.methods
        .getBalance()
        .accounts({
          userStake: userStakePda,
          pool: poolPda,
          user: user.publicKey,
        })
        .view();

      console.log("Current balance:", balance.toNumber() / anchor.web3.LAMPORTS_PER_SOL, "SOL");
      assert.isAbove(balance.toNumber(), 0);
      // Balance should be at least the staked amount
      assert.isAtLeast(balance.toNumber(), 1 * anchor.web3.LAMPORTS_PER_SOL);
    } catch (error) {
      console.error("Get balance failed:", error);
      throw error;
    }
  });

  it("Unstakes part of SOL", async () => {
    const unstakeAmount = 0.5 * anchor.web3.LAMPORTS_PER_SOL;

    try {
      // Ensure vault has enough lamports
      const vaultBalance = await provider.connection.getBalance(vaultPda);
      if (vaultBalance < unstakeAmount) {
        await provider.connection.confirmTransaction(
          await provider.connection.requestAirdrop(vaultPda, unstakeAmount + anchor.web3.LAMPORTS_PER_SOL)
        );
      }

      const tx = await program.methods
        .unstakeSol(new anchor.BN(unstakeAmount))
        .accounts({
          userStake: userStakePda,
          pool: poolPda,
          vault: vaultPda,
          user: user.publicKey,
          systemProgram: anchor.web3.SystemProgram.programId,
        })
        .rpc();

      console.log("Unstake transaction signature:", tx);
      await provider.connection.confirmTransaction(tx);

      const userStakeAccount = await program.account.userStake.fetch(userStakePda);
      const poolAccount = await program.account.pool.fetch(poolPda);
      
      console.log("Remaining staked amount:", userStakeAccount.amountStaked.toNumber() / anchor.web3.LAMPORTS_PER_SOL, "SOL");
      console.log("Pool total staked:", poolAccount.totalStaked.toNumber() / anchor.web3.LAMPORTS_PER_SOL, "SOL");
      
      // The remaining amount should be less than the original 1 SOL
      assert.isBelow(userStakeAccount.amountStaked.toNumber(), 1 * anchor.web3.LAMPORTS_PER_SOL);
      assert.isBelow(poolAccount.totalStaked.toNumber(), 1 * anchor.web3.LAMPORTS_PER_SOL);
      
      console.log("Unstaking completed successfully");
    } catch (error) {
      console.error("Unstaking failed:", error);
      throw error;
    }
  });
});