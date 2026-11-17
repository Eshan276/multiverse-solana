// Every program call runs with a 256 KiB heap (the program's bump allocator expects it) and a raised CU limit.

import { ComputeBudgetProgram, type TransactionInstruction } from "@solana/web3.js";

export const HEAP_BYTES = 256 * 1024;
export const CU_LIMIT = 1_400_000;

export function budget(units = CU_LIMIT, microLamports = 0): TransactionInstruction[] {
  const ixs = [ComputeBudgetProgram.requestHeapFrame({ bytes: HEAP_BYTES }), ComputeBudgetProgram.setComputeUnitLimit({ units })];
  if (microLamports > 0) ixs.push(ComputeBudgetProgram.setComputeUnitPrice({ microLamports }));
  return ixs;
}
