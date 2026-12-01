//! Scrapyfy administrator overrides: current country, cache sizing and the
//! browser executable pattern.
//!
//! The overrides are persisted inside the shared application configuration
//! (`data/config.json`) through Core's generic `additional_options` map, so
//! Core never needs to know their semantics. This module owns everything
//! Scrapyfy specific: configuration keys, validation, command-line precedence
//! resolution, and conversion to the runtime cache configuration.
//! Command-line values always win over the persisted overrides.

use anyhow::{bail, Result};
use arachnea_core::controler::options::CoreApplicationOptions;
use std::path::PathBuf;

use super::{
    ScraperCacheConfig, DEFAULT_CACHE_BLOCK_SIZE_KIB, DEFAULT_CACHE_MAX_DISK_KIB,
    DEFAULT_CACHE_MAX_MEMORY_KIB,
};

pub use crate::CURRENT_COUNTRY_KEY;

pub use crate::CACHE_MAX_DISK_BYTES_KEY;

pub use crate::CACHE_MAX_MEMORY_BYTES_KEY;

pub use crate::CACHE_BLOCK_SIZE_KEY;

pub use crate::CHROME_EXECUTABLE_KEY;

use crate::{DEFAULT_CHROME_EXECUTABLE_PATTERN, SCRAPER_KIB as KIB};

/// Administrator-managed scraper runtime overrides.
///
/// `None` fields keep the runtime default untouched (100 MiB disk / 32 MiB
/// memory / 16 MiB block size for the cache, automatic detection for the
/// current country, and the default browser executable pattern).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScraperAdminSettings {
    /// Explicit current-country override (two-letter uppercase ISO code).
    pub current_country: Option<String>,
    /// Override of the maximum on-disk server cache size in K (kilobytes).
    pub cache_max_disk_bytes: Option<u64>,
    /// Override of the maximum in-memory server cache size in K (kilobytes).
    pub cache_max_memory_bytes: Option<u64>,
    /// Override of the cache block size in K (kilobytes).
    pub cache_block_size_bytes: Option<u64>,
    /// Browser executable pattern or absolute path used by `chaser-cf`.
    ///
    /// `None` uses [`DEFAULT_CHROME_EXECUTABLE_PATTERN`].
    pub chrome_executable: Option<String>,
}

impl ScraperAdminSettings {
    /// Extracts the overrides persisted in the application configuration.
    ///
    /// Unparsable persisted values are ignored so a corrupted entry never
    /// prevents the application from starting.
    ///
    /// # Arguments
    /// * `configuration` - Persisted application configuration.
    pub fn from_configuration(configuration: &CoreApplicationOptions) -> Self {
        Self {
            current_country: configuration
                .additional_option(CURRENT_COUNTRY_KEY)
                .map(str::to_string),
            cache_max_disk_bytes: configuration
                .additional_option(CACHE_MAX_DISK_BYTES_KEY)
                .and_then(|value| value.parse().ok()),
            cache_max_memory_bytes: configuration
                .additional_option(CACHE_MAX_MEMORY_BYTES_KEY)
                .and_then(|value| value.parse().ok()),
            cache_block_size_bytes: configuration
                .additional_option(CACHE_BLOCK_SIZE_KEY)
                .and_then(|value| value.parse().ok()),
            chrome_executable: configuration
                .additional_option(CHROME_EXECUTABLE_KEY)
                .map(str::to_string)
                .filter(|value| !value.trim().is_empty()),
        }
    }

    /// Returns the effective browser executable pattern.
    ///
    /// # Returns
    ///
    /// The configured pattern or [`DEFAULT_CHROME_EXECUTABLE_PATTERN`].
    pub fn effective_chrome_executable(&self) -> &str {
        self.chrome_executable
            .as_deref()
            .unwrap_or(DEFAULT_CHROME_EXECUTABLE_PATTERN)
    }

    /// Resolves the effective browser executable pattern.
    ///
    /// # Returns
    ///
    /// The resolved path when the file exists, or `None` to keep the solver's
    /// `CHROME_BIN` and system-Chrome fallback behavior.
    ///
    /// # Errors
    ///
    /// Returns an error when the configured pattern is invalid.
    pub fn resolved_chrome_executable(&self) -> Result<Option<PathBuf>> {
        resolve_chrome_executable(self.effective_chrome_executable())
    }

    /// Returns the effective cache bound in K, or the runtime default.
    fn effective_disk_kib(&self) -> u64 {
        self.cache_max_disk_bytes
            .unwrap_or(DEFAULT_CACHE_MAX_DISK_KIB)
    }

    /// Returns the effective memory bound in K, or the runtime default.
    fn effective_memory_kib(&self) -> u64 {
        self.cache_max_memory_bytes
            .unwrap_or(DEFAULT_CACHE_MAX_MEMORY_KIB)
    }

    /// Returns the effective block size in K, or the runtime default.
    fn effective_block_kib(&self) -> u64 {
        self.cache_block_size_bytes
            .unwrap_or(DEFAULT_CACHE_BLOCK_SIZE_KIB)
    }

    /// Validates every override value.
    ///
    /// # Errors
    /// Returns an error when the country is not a two-letter uppercase code, a
    /// cache size is zero, the browser executable pattern is invalid, the
    /// block size is not a multiple of 4 K, or the block size is not strictly
    /// smaller than the effective disk and memory bounds (which fall back to
    /// their defaults when not overridden).
    pub fn validate(&self) -> Result<()> {
        if let Some(country) = &self.current_country {
            validate_current_country(country)?;
        }
        if let Some(pattern) = &self.chrome_executable {
            arachnea_core::application::resolve_executable_pattern(pattern).map_err(|error| {
                anyhow::anyhow!("`{CHROME_EXECUTABLE_KEY}` is invalid: {error}")
            })?;
        }
        for (name, value) in [
            (CACHE_MAX_DISK_BYTES_KEY, self.cache_max_disk_bytes),
            (CACHE_MAX_MEMORY_BYTES_KEY, self.cache_max_memory_bytes),
            (CACHE_BLOCK_SIZE_KEY, self.cache_block_size_bytes),
        ] {
            if value == Some(0) {
                bail!("`{name}` must be greater than zero.");
            }
        }
        let block_kib = self.effective_block_kib();
        if !block_kib.is_multiple_of(4) {
            bail!("`{CACHE_BLOCK_SIZE_KEY}` must be a multiple of 4 K, got `{block_kib}` K.");
        }
        let disk_kib = self.effective_disk_kib();
        if block_kib >= disk_kib {
            bail!(
                "`{CACHE_BLOCK_SIZE_KEY}` ({block_kib} K) must be smaller than the disk cache size ({disk_kib} K)."
            );
        }
        let memory_kib = self.effective_memory_kib();
        if block_kib >= memory_kib {
            bail!(
                "`{CACHE_BLOCK_SIZE_KEY}` ({block_kib} K) must be smaller than the memory cache size ({memory_kib} K)."
            );
        }
        Ok(())
    }

    /// Resolves the effective settings: the command line wins over the
    /// persisted override, which wins over the runtime default.
    ///
    /// # Arguments
    /// * `cli` - Command-line-pinned settings (`None` fields are unpinned).
    pub fn merged_overriding(self, cli: &ScraperAdminSettings) -> ScraperAdminSettings {
        ScraperAdminSettings {
            current_country: cli.current_country.clone().or(self.current_country),
            cache_max_disk_bytes: cli.cache_max_disk_bytes.or(self.cache_max_disk_bytes),
            cache_max_memory_bytes: cli.cache_max_memory_bytes.or(self.cache_max_memory_bytes),
            cache_block_size_bytes: cli.cache_block_size_bytes.or(self.cache_block_size_bytes),
            chrome_executable: cli.chrome_executable.clone().or(self.chrome_executable),
        }
    }

    /// Writes these overrides into the application configuration.
    ///
    /// A `None` field removes the corresponding configuration key so the
    /// runtime default applies again.
    ///
    /// # Arguments
    /// * `configuration` - Configuration to update in place.
    pub fn apply_to_configuration(&self, configuration: &mut CoreApplicationOptions) {
        configuration.set_additional_option(CURRENT_COUNTRY_KEY, self.current_country.clone());
        configuration.set_additional_option(
            CACHE_MAX_DISK_BYTES_KEY,
            self.cache_max_disk_bytes.map(|kib| kib.to_string()),
        );
        configuration.set_additional_option(
            CACHE_MAX_MEMORY_BYTES_KEY,
            self.cache_max_memory_bytes.map(|kib| kib.to_string()),
        );
        configuration.set_additional_option(
            CACHE_BLOCK_SIZE_KEY,
            self.cache_block_size_bytes.map(|kib| kib.to_string()),
        );
        configuration.set_additional_option(CHROME_EXECUTABLE_KEY, self.chrome_executable.clone());
    }

    /// Resolves the effective cache configuration, or `None` when no override
    /// applies so consumers keep the runtime default.
    ///
    /// This is the only place where the K (kilobyte) overrides are converted
    /// to bytes.
    pub fn scraper_cache_config(&self) -> Option<ScraperCacheConfig> {
        if self.cache_max_disk_bytes.is_none()
            && self.cache_max_memory_bytes.is_none()
            && self.cache_block_size_bytes.is_none()
        {
            return None;
        }
        let mut config = ScraperCacheConfig::default();
        if let Some(kib) = self.cache_max_disk_bytes {
            config.max_disk_bytes = kib * KIB;
        }
        if let Some(kib) = self.cache_max_memory_bytes {
            config.max_memory_bytes = kib * KIB;
        }
        if let Some(kib) = self.cache_block_size_bytes {
            config.block_size_bytes = kib * KIB;
        }
        Some(config)
    }
}

#[cfg(test)]
#[path = "../../tests/scrapyfy/admin_settings.rs"]
mod tests;

/// Resolves a browser executable pattern and verifies that the file exists.
///
/// # Arguments
///
/// * `pattern` - Executable path pattern or absolute executable path. Supports
///   `{target}` and `{exe:name}` placeholders.
///
/// # Returns
///
/// The resolved path when the file exists, or `None` to keep the solver's
/// `CHROME_BIN` and system-Chrome fallback behavior.
///
/// # Errors
///
/// Returns an error when the pattern is invalid.
pub fn resolve_chrome_executable(pattern: &str) -> Result<Option<PathBuf>> {
    let path = arachnea_core::application::resolve_executable_pattern(pattern)?;
    if path.is_file() {
        return Ok(Some(path));
    }
    Ok(None)
}

/// Validates one current-country override value.
///
/// # Arguments
///
/// * `country` - Country-code text, trimmed and converted to uppercase ASCII.
///
/// # Errors
/// Returns an error when the value is not a two-letter uppercase ASCII code.
pub fn validate_current_country(country: &str) -> Result<()> {
    let valid = country.len() == 2 && country.bytes().all(|byte| byte.is_ascii_uppercase());
    if !valid {
        bail!("Current country override must be a two-letter uppercase ISO code, got `{country}`.");
    }
    Ok(())
}
