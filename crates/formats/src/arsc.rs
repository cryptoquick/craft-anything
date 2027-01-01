//! Android compiled resource tables (`resources.arsc`): the global string pool, packages, type
//! and key string pools, type specs, and typed entries per configuration (locale, density,
//! orientation, SDK level…). The reader comes from `craft-android-res` in craft-libs.

use crate::FormatError;

pub use craft_android_res::arsc::{BagItem, Entry, Limits, Package, Table, TypeInfo};

/// Qualifier the shared reader emits for AOSP `CONFIG_MNC_ZERO` (0xFFFF).
const SHARED_MNC_ZERO: &str = "mnc65535";
/// Directory qualifier AOSP prints for that sentinel: MNC 0, not unspecified.
const MNC_ZERO: &str = "mnc0";

/// Decode a resource table within `limits`.
pub fn parse(data: &[u8], limits: Limits) -> Result<Table, FormatError> {
    let mut table = craft_android_res::arsc::parse(data, limits).map_err(FormatError::from)?;
    remap_config_mnc_zero(&mut table);
    Ok(table)
}

/// AOSP stores MNC 0 as `CONFIG_MNC_ZERO` (0xFFFF) so it is distinct from an unspecified MNC (0).
/// The shared reader prints that sentinel as `mnc65535`; this app reports `mnc0`.
fn remap_config_mnc_zero(table: &mut Table) {
    for pkg in &mut table.packages {
        for ty in &mut pkg.types {
            for cfg in &mut ty.configs {
                remap_mnc_zero_qualifier(cfg);
            }
        }
    }
    for entry in &mut table.entries {
        remap_mnc_zero_qualifier(&mut entry.config);
    }
}

fn remap_mnc_zero_qualifier(config: &mut String) {
    if config.split('-').all(|part| part != SHARED_MNC_ZERO) {
        return;
    }
    let mut out = String::with_capacity(config.len());
    for (i, part) in config.split('-').enumerate() {
        if i != 0 {
            out.push('-');
        }
        out.push_str(if part == SHARED_MNC_ZERO { MNC_ZERO } else { part });
    }
    *config = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_anything_testkit::android as fx;

    #[test]
    fn hostile() {
        let s = fx::resources_arsc();
        for m in craft_anything_testkit::mutations(&s) {
            let _ = parse(&m, Limits { max_entries: 1000, ..Limits::default() });
        }
        for len in 0..s.len() {
            let _ = parse(&s[..len], Limits::default());
        }
        for seed in 0..64 {
            let mut n = craft_anything_testkit::noise(seed, 1024);
            n[0] = 2;
            n[1] = 0;
            n[2] = 12;
            n[3] = 0;
            n[4..8].copy_from_slice(&1024u32.to_le_bytes());
            n[12] = 0;
            n[13] = 2;
            let _ = parse(&n, Limits::default());
        }
    }

    fn config_table(fill: impl FnOnce(&mut [u8])) -> Option<Table> {
        let mut cfg = [0u8; 64];
        cfg[0] = 64;
        fill(&mut cfg);
        parse(&fx::resources_arsc_with_config(&cfg), Limits::default()).ok()
    }

    #[test]
    fn aosp_mnc_zero_sentinel_is_mnc0_on_entries_and_type_configs() {
        let table = config_table(|c| c[6..8].fill(255));
        let entry = table.as_ref().and_then(|t| t.entries.first());
        assert_eq!(entry.map(|e| e.config.as_str()), Some("mnc0"));
        let type_cfg = table.as_ref().and_then(|t| t.packages.first()).and_then(|p| p.types.first()).and_then(|ty| ty.configs.first());
        assert_eq!(type_cfg.map(String::as_str), Some("mnc0"));
    }

    #[test]
    fn aosp_mnc_zero_sentinel_keeps_other_qualifiers() {
        let table = config_table(|c| {
            c[4..6].copy_from_slice(&310u16.to_le_bytes());
            c[6..8].fill(255);
        });
        let entry = table.as_ref().and_then(|t| t.entries.first());
        assert_eq!(entry.map(|e| e.config.as_str()), Some("mcc310-mnc0"));
    }
}
