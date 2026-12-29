// SPDX-License-Identifier: AGPL-3.0-or-later

//! `freemapper share`: one project to an Android tablet and back over the local network.
//!
//! Two servers run: the tablet's on an address of the local network, and the page with the QR code
//! on 127.0.0.1 with a token of its own, so nobody else in the network can read the code from it.
//! `docs/transfer-protocol.md` describes what the tablet's server answers.

mod files;
mod network;
mod returns;
mod server;

use std::io::IsTerminal as _;
use std::net::Ipv4Addr;
use std::path::Path;

use crate::text::{text, v};

/// Shares the project in `dir` on `address`, or on the one of the default network, until Ctrl+C.
pub fn run(dir: &Path, address: Option<Ipv4Addr>, no_browser: bool) -> anyhow::Result<()> {
    // A folder that is no project is refused before anything listens.
    freemapper::project::ProjectFile::load(dir)?;
    let address = network::pick(address)?;
    tokio::runtime::Runtime::new()?.block_on(async {
        let share = server::Share::start(dir, address).await?;
        // The first line is the address of the page, as with `select`.
        println!("{}", share.desktop.url);
        println!(
            "{}",
            text(
                "cli-share-connect",
                &[
                    ("address", v(share.tablet.address)),
                    ("code", v(&share.state.code)),
                ],
            )
        );
        // Only for a person: whoever reads the output through a pipe wants the lines.
        if std::io::stdout().is_terminal() {
            anstream::println!("\n{}", server::qr_terminal(&share.tablet.url));
        }
        println!("{}", text("share-not-encrypted", &[]));
        println!(
            "{}",
            text("cli-share-running", &[("path", v(dir.display()))])
        );
        show_page(&share.desktop.url, no_browser, freemapper_web::open_browser);
        tokio::signal::ctrl_c().await?;
        for kept in returns::pending(dir) {
            let folder = v(kept.folder.display());
            eprintln!("{}", text("cli-share-pending", &[("folder", folder)]));
        }
        anyhow::Ok(())
    })
}

/// Opens the page at `url` with `open`, unless the person asked for no browser.
fn show_page(url: &str, no_browser: bool, open: impl FnOnce(&str) -> std::io::Result<()>) {
    if !no_browser && let Err(e) = open(url) {
        eprintln!("{}", text("cli-select-no-browser", &[("error", v(e))]));
    }
}

#[cfg(test)]
mod tests;
