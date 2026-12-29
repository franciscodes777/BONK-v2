import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import {
  Keypair,
  PublicKey,
  SystemProgram,
  LAMPORTS_PER_SOL,
} from "@solana/web3.js";
import {
  TOKEN_PROGRAM_ID,
  ASSOCIATED_TOKEN_PROGRAM_ID,
  createMint,
  createAssociatedTokenAccount,
  mintTo,
  getAccount,
} from "@solana/spl-token";
import { expect } from "chai";

describe("BONK v2", function () {
  this.timeout(1_000_000);

  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.BonkV2 as Program<any>;
  const methods = program.methods as any;
  const accounts = program.account as any;

  const payer = (provider.wallet as any).payer as Keypair;
  const admin = provider.wallet.publicKey;

  const ADMIN = new PublicKey(
    "5norFyEWJh2waUXa1tjxnixHxFvgYFBRabzBexdcYbj7"
  );

  const TOKEN_DECIMALS = 5;

  // Amounts are raw token units with 5 decimals.
  const LEGACY_USER_BALANCE = 10_000_000;
  const MIGRATION_RESERVE = 5_000_000;
  const SUCCESSFUL_MIGRATION = 1_000_000;

  const MIGRATION_ALLOCATION_CAP =
    3_500_000_000_000_000_000;

  const user = Keypair.generate();
  const unauthorized = Keypair.generate();

  let legacyMint: PublicKey;
  let newMintKeypair: Keypair;
  let newMint: PublicKey;

  let tokenState: PublicKey;
  let mintAuthority: PublicKey;

  let migration: PublicKey;
  let migrationAuthority: PublicKey;

  let userLegacy: PublicKey;
  let userNew: PublicKey;
  let adminNew: PublicKey;
  let vault: PublicKey;

  let startTime: number;

  async function expectFailure(
    promise: Promise<any>,
    expected: string
  ) {
    let failed = false;

    try {
      await promise;
    } catch (error: any) {
      failed = true;

      const message = String(error);

      expect(
        message.toLowerCase(),
        `Expected error containing "${expected}", received: ${message}`
      ).to.include(expected.toLowerCase());
    }

    expect(failed, `Expected transaction to fail with ${expected}`).to.equal(
      true
    );
  }

  async function fundWallet(publicKey: PublicKey) {
    const signature = await provider.connection.requestAirdrop(
      publicKey,
      3 * LAMPORTS_PER_SOL
    );

    const latest = await provider.connection.getLatestBlockhash();

    await provider.connection.confirmTransaction(
      {
        signature,
        ...latest,
      },
      "confirmed"
    );
  }

  async function waitUntil(timestamp: number) {
    const delay = timestamp * 1000 - Date.now();

    if (delay > 0) {
      await new Promise((resolve) => setTimeout(resolve, delay + 1000));
    }
  }

  async function mintAllocation(
    allocation: any,
    amount: number,
    destination: PublicKey
  ) {
    return methods
      .mintAllocation(allocation, new anchor.BN(amount.toString()))
      .accounts({
        authority: admin,
        tokenState,
        mint: newMint,
        destination,
        mintAuthority,
        migration,
        newMint,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .rpc();
  }

  async function migrate(amount: number) {
    return methods
      .migrate(new anchor.BN(amount.toString()))
      .accounts({
        user: user.publicKey,
        migration,
        legacyMint,
        newMint,
        userLegacy,
        userNew,
        migrationAuthority,
        vault,
        tokenProgram: TOKEN_PROGRAM_ID,
      })
      .signers([user])
      .rpc();
  }

  before(async function () {
    expect(admin.toBase58()).to.equal(ADMIN.toBase58());

    await fundWallet(user.publicKey);
    await fundWallet(unauthorized.publicKey);

    // Derive BONK v2 program addresses.
    [tokenState] = PublicKey.findProgramAddressSync(
      [Buffer.from("token_state")],
      program.programId
    );

    [mintAuthority] = PublicKey.findProgramAddressSync(
      [Buffer.from("mint_authority")],
      program.programId
    );

    [migration] = PublicKey.findProgramAddressSync(
      [Buffer.from("migration")],
      program.programId
    );

    [migrationAuthority] = PublicKey.findProgramAddressSync(
      [Buffer.from("migration_authority")],
      program.programId
    );

    // Create the old BONK mint with the required matching decimals.
    legacyMint = await createMint(
      provider.connection,
      payer,
      admin,
      null,
      TOKEN_DECIMALS
    );

    // The new mint is initialized and controlled by the program.
    newMintKeypair = Keypair.generate();
    newMint = newMintKeypair.publicKey;

    userLegacy = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      legacyMint,
      user.publicKey
    );

    await mintTo(
      provider.connection,
      payer,
      legacyMint,
      userLegacy,
      payer,
      LEGACY_USER_BALANCE
    );

    console.log("BONK v2 test setup");
    console.log("Admin:", admin.toBase58());
    console.log("Program:", program.programId.toBase58());
    console.log("Legacy mint:", legacyMint.toBase58());
    console.log("New mint:", newMint.toBase58());
    console.log("Token state:", tokenState.toBase58());
    console.log("Migration:", migration.toBase58());
  });

  it("initializes the BONK v2 token with five decimals", async function () {
    await methods
      .initializeToken()
      .accounts({
        authority: admin,
        mintAuthority,
        mint: newMint,
        tokenState,
        tokenProgram: TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .signers([newMintKeypair])
      .rpc();

    const mintInfo = await provider.connection.getParsedAccountInfo(
      newMint
    );

    expect(mintInfo.value).to.not.equal(null);

    const state = await accounts.tokenState.fetch(tokenState);

    expect(state.authority.toBase58()).to.equal(admin.toBase58());
    expect(state.mint.toBase58()).to.equal(newMint.toBase58());
    expect(state.mintedTotal.toString()).to.equal("0");

    const parsed: any = mintInfo.value!.data;

    expect(parsed.parsed.info.decimals).to.equal(TOKEN_DECIMALS);
  });

  it("creates the user's and administrator's BONK v2 token accounts", async function () {
    userNew = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      newMint,
      user.publicKey
    );

    adminNew = await createAssociatedTokenAccount(
      provider.connection,
      payer,
      newMint,
      admin
    );

    expect(userNew).to.be.instanceOf(PublicKey);
    expect(adminNew).to.be.instanceOf(PublicKey);
  });

  it("initializes migration and creates the migration vault", async function () {
    startTime = Math.floor(Date.now() / 1000) + 30;

    vault = PublicKey.findProgramAddressSync(
      [
        migrationAuthority.toBuffer(),
        TOKEN_PROGRAM_ID.toBuffer(),
        newMint.toBuffer(),
      ],
      ASSOCIATED_TOKEN_PROGRAM_ID
    )[0];

    await methods
      .initializeMigration(new anchor.BN(startTime))
      .accounts({
        authority: admin,
        treasury: admin,
        legacyMint,
        newMint,
        tokenState,
        migration,
        migrationAuthority,
        vault,
        tokenProgram: TOKEN_PROGRAM_ID,
        associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
        systemProgram: SystemProgram.programId,
      })
      .rpc();

    const state = await accounts.migrationState.fetch(migration);

    expect(state.authority.toBase58()).to.equal(admin.toBase58());
    expect(state.legacyMint.toBase58()).to.equal(legacyMint.toBase58());
    expect(state.newMint.toBase58()).to.equal(newMint.toBase58());
    expect(state.vault.toBase58()).to.equal(vault.toBase58());
    expect(state.active).to.equal(true);
    expect(state.finalized).to.equal(false);
    expect(state.extended).to.equal(false);
    expect(state.migrated.toString()).to.equal("0");

    expect(state.deadline.toNumber()).to.equal(
      startTime + 180 * 86400
    );
  });

  it("rejects a zero-value allocation mint", async function () {
    await expectFailure(
      mintAllocation(
        { migration: {} },
        0,
        vault
      ),
      "ZeroAmount"
    );
  });

  it("rejects migration allocation exceeding its allocation cap", async function () {
    await expectFailure(
      mintAllocation(
        { migration: {} },
        MIGRATION_ALLOCATION_CAP + 1,
        vault
      ),
      "AllocationExceeded"
    );

    const state = await accounts.tokenState.fetch(tokenState);

    expect(state.mintedMigration.toString()).to.equal("0");
    expect(state.mintedTotal.toString()).to.equal("0");
  });

  it("mints the migration reserve through the program", async function () {
    await mintAllocation(
      { migration: {} },
      MIGRATION_RESERVE,
      vault
    );

    const vaultAccount = await getAccount(
      provider.connection,
      vault
    );

    expect(vaultAccount.amount).to.equal(
      BigInt(MIGRATION_RESERVE)
    );

    const state = await accounts.tokenState.fetch(tokenState);

    expect(state.mintedMigration.toString()).to.equal(
      MIGRATION_RESERVE.toString()
    );

    expect(state.mintedTotal.toString()).to.equal(
      MIGRATION_RESERVE.toString()
    );
  });

  it("rejects migration before the configured start time", async function () {
    await expectFailure(
      migrate(SUCCESSFUL_MIGRATION),
      "NotStarted"
    );
  });

  it("rejects a zero-value migration", async function () {
    await expectFailure(
      migrate(0),
      "ZeroAmount"
    );
  });

  it("rejects migration when the reserve is insufficient without burning old tokens", async function () {
    const oldBefore = await getAccount(
      provider.connection,
      userLegacy
    );

    await expectFailure(
      migrate(MIGRATION_RESERVE + 1),
      "ReserveLow"
    );

    const oldAfter = await getAccount(
      provider.connection,
      userLegacy
    );

    // The failed transaction must not burn the user's old tokens.
    expect(oldAfter.amount).to.equal(oldBefore.amount);
  });

  it("rejects migration when the user's legacy balance is insufficient", async function () {
    const oldBefore = await getAccount(
      provider.connection,
      userLegacy
    );

    await expectFailure(
      migrate(LEGACY_USER_BALANCE + 1),
      "insufficient"
    );

    const oldAfter = await getAccount(
      provider.connection,
      userLegacy
    );

    expect(oldAfter.amount).to.equal(oldBefore.amount);
  });

  it("migrates old BONK tokens into an equal amount of BONK v2", async function () {
    await waitUntil(startTime);

    const oldBefore = await getAccount(
      provider.connection,
      userLegacy
    );

    const newBefore = await getAccount(
      provider.connection,
      userNew
    );

    const vaultBefore = await getAccount(
      provider.connection,
      vault
    );

    await migrate(SUCCESSFUL_MIGRATION);

    const oldAfter = await getAccount(
      provider.connection,
      userLegacy
    );

    const newAfter = await getAccount(
      provider.connection,
      userNew
    );

    const vaultAfter = await getAccount(
      provider.connection,
      vault
    );

    expect(oldBefore.amount - oldAfter.amount).to.equal(
      BigInt(SUCCESSFUL_MIGRATION)
    );

    expect(newAfter.amount - newBefore.amount).to.equal(
      BigInt(SUCCESSFUL_MIGRATION)
    );

    expect(vaultBefore.amount - vaultAfter.amount).to.equal(
      BigInt(SUCCESSFUL_MIGRATION)
    );

    const state = await accounts.migrationState.fetch(migration);

    expect(state.migrated.toString()).to.equal(
      SUCCESSFUL_MIGRATION.toString()
    );
  });

  it("rejects migration extension by an unauthorized wallet", async function () {
    await expectFailure(
      methods
        .extendMigration()
        .accounts({
          authority: unauthorized.publicKey,
          migration,
        })
        .signers([unauthorized])
        .rpc(),
      "has_one"
    );
  });

  it("extends the migration deadline by exactly 30 days", async function () {
    const beforeState = await accounts.migrationState.fetch(
      migration
    );

    const oldDeadline = beforeState.deadline.toNumber();

    await methods
      .extendMigration()
      .accounts({
        authority: admin,
        migration,
      })
      .rpc();

    const afterState = await accounts.migrationState.fetch(
      migration
    );

    expect(afterState.extended).to.equal(true);

    expect(afterState.deadline.toNumber()).to.equal(
      oldDeadline + 30 * 86400
    );
  });

  it("rejects a second migration extension", async function () {
    await expectFailure(
      methods
        .extendMigration()
        .accounts({
          authority: admin,
          migration,
        })
        .rpc(),
      "AlreadyExtended"
    );
  });

  it("preserves the expected token supply and migration accounting", async function () {
    const token = await accounts.tokenState.fetch(tokenState);
    const migrationState = await accounts.migrationState.fetch(
      migration
    );

    const vaultAccount = await getAccount(
      provider.connection,
      vault
    );

    expect(token.mintedTotal.toString()).to.equal(
      MIGRATION_RESERVE.toString()
    );

    expect(token.mintedMigration.toString()).to.equal(
      MIGRATION_RESERVE.toString()
    );

    expect(migrationState.migrated.toString()).to.equal(
      SUCCESSFUL_MIGRATION.toString()
    );

    expect(vaultAccount.amount).to.equal(
      BigInt(MIGRATION_RESERVE - SUCCESSFUL_MIGRATION)
    );

    expect(migrationState.active).to.equal(true);
    expect(migrationState.finalized).to.equal(false);
  });
});