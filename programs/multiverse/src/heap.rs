//! A 256 KiB bump heap instead of the default 32 KiB: the logic clones markets, pools and books and builds
//! per-world vectors. Every transaction must request the frame: `ComputeBudgetInstruction::request_heap_frame(
//! 262_144)`. Without it the first allocation past 32 KiB fails.

#[cfg(all(feature = "custom-heap", target_os = "solana", not(feature = "no-entrypoint")))]
pub const HEAP_LENGTH: usize = 256 * 1024;

#[cfg(all(feature = "custom-heap", target_os = "solana", not(feature = "no-entrypoint")))]
#[global_allocator]
static ALLOCATOR: solana_program_entrypoint::BumpAllocator = unsafe {
    solana_program_entrypoint::BumpAllocator::with_fixed_address_range(
        solana_program_entrypoint::HEAP_START_ADDRESS as usize,
        HEAP_LENGTH,
    )
};
