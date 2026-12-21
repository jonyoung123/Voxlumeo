//! Shared text processing: normalisation, tokens and the ranked phrase index.
//! Single owner of text matching for Scripture, hymns and books (ADR-0001 §4).

pub mod index;
pub mod normalize;
