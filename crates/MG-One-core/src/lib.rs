#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]

#[cfg(not(feature = "std"))]
extern crate alloc;

pub mod ccsds;
pub mod error;
pub mod types;

#[cfg(feature = "xtce")]
pub mod xtce;
