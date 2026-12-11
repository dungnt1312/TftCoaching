//! Downloads every icon of the current meta into `$TFT_CACHE_DIR\icons` (release workflow: the
//! folder is zipped next to the exe and seeds the cache on first start, see `icon_seed_bundle`).
//!   $env:TFT_CACHE_DIR = "dist\cache"; cargo run --release -p tft-core --example prefetch_icons

use tft_core::icon_cache::{all_icons, download_missing, icon_path};
use tft_core::meta_stats_filter::StatsFilter;

fn main() -> anyhow::Result<()> {
    anyhow::ensure!(std::env::var_os("TFT_CACHE_DIR").is_some(), "set TFT_CACHE_DIR to the output folder");
    let snapshot = tft_core::metatft_client::fetch_snapshot(StatsFilter::default(), true)?;
    let wanted = all_icons(&snapshot);
    // Two passes: the second retries icons that failed on a network hiccup.
    let added = download_missing(&wanted) + download_missing(&wanted);
    let have = wanted.iter().filter(|(k, s)| icon_path(*k, s).exists()).count();
    println!("icons: {have}/{} on disk ({added} downloaded)", wanted.len());
    // A bundle missing most icons would defeat its purpose: fail the release instead.
    anyhow::ensure!(have * 10 >= wanted.len() * 9, "too many icons missing ({have}/{})", wanted.len());
    Ok(())
}
