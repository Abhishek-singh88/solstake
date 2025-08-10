const anchor = require("@coral-xyz/anchor");

const programId = new anchor.web3.PublicKey("3F88HRKfjiDLjUrbY11ZuQjxnb161J62c1mYNNxYRTsa");

const [vaultPda, vaultBump] = anchor.web3.PublicKey.findProgramAddressSync(
  [Buffer.from("vault")],
  programId
);

console.log(" Vault PDA Address:", vaultPda.toString());
console.log(" Copy this address for the transfer command");
console.log(`solana transfer ${vaultPda.toString()} 5 --allow-unfunded-recipient`);