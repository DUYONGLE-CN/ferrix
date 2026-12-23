// SPDX-License-Identifier: GPL-2.0-only

//! FERRIX hello module.
//!
//! Minimal Rust module used to validate the FERRIX build and boot integration.

use kernel::prelude::*;

module! {
    type: FerrixHello,
    name: "ferrix_hello",
    authors: ["The FERRIX Authors"],
    description: "FERRIX minimal Rust module",
    license: "GPL",
}

struct FerrixHello;

impl kernel::Module for FerrixHello {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        pr_info!("FERRIX Rust module loaded\n");
        Ok(FerrixHello)
    }
}

impl Drop for FerrixHello {
    fn drop(&mut self) {
        pr_info!("FERRIX Rust module unloaded\n");
    }
}
