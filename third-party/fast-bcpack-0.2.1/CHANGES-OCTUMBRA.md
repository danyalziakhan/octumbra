# Changes from fast-bcpack 0.2.1

This is Sergey Aksenov's fast-bcpack 0.2.1 as published on crates.io, without its examples and tools, with these
changes for speed. What it decodes, and what it refuses, is the same.

- `src/rans/avx2.rs`: the symbol search adds up the segments in a tree instead of a chain of blends, and divides from
  where symbol 0 would start, which gives the symbol at once. The lanes' masks stay in vectors.
- `src/rans.rs`: the buffer for the records is not cleared for each chunk.
- `src/bc7/avx2.rs` (new), with `src/bc7/bmi2.rs`, `src/bc7.rs`, `src/table_file.rs` and `src/lib.rs`: BC7 blocks are
  rebuilt with AVX2 and without branches, from tables prepared once.
- `src/bcn/avx2.rs` (new), with `src/bcn.rs`: BC3, BC4 and BC5 blocks are rebuilt with AVX2 and BMI2, 16 pixel pairs
  looked up at once.
- `src/format.rs`, `src/bc2.rs`, `src/bc6h.rs`: a block's two references are put together without a loop over their bits.

It is a member of the workspace, so `Cargo.toml` has no profile of its own.

The tests run with `cargo test --release -p fast-bcpack`. `blocks_match_the_gdk_decoder` also needs
`-- --include-ignored` and `BCPACK_TABLES` set to `crates/larp-formats/src/bcpack/bcpack-tables.bin`.
