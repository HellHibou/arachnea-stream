#![warn(missing_docs)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Arachnea backend executable: wires scraper sources and controller backends.

use anyhow::{bail, Context, Result};
use std::sync::Arc;

use arachnea_core::{
    application::{self, ApplicationOptionsProvider},
    controler::options::{ApplicationMode, CoreApplicationOptions, DEFAULT_SERVER_PORT},
    persistence::CredentialsStore,
};
use arachnea_scrapyfy::admin::{register_admin_service, ReloadCoordinator};
use arachnea_scrapyfy::*;
use arachnea_stream::{ReloadableStreamScraper, StreamScraper, StreamScraperBuildOptions};

use arachnea_scrapyfy::{admin::ScrapyfyAdminRuntimeAdapter, TypedServiceCredentialsStore};
use arachnea_stream::DEFAULT_SERVER_CREDENTIALS_KEY;

use arachnea_stream::CONFIGURATION_PATH;

/// Returns the absolute persisted application configuration path.
fn configuration_path() -> std::path::PathBuf {
    std::path::PathBuf::from(application::get_application_data_path(CONFIGURATION_PATH))
}

/// Parsed settings needed only when starting the backend controller.
struct RuntimeOptions {
    /// Effective options after command-line overrides.
    options: SrcapyfyApplicationOptions,
    /// Persisted core settings captured before command-line overrides.
    configuration: CoreApplicationOptions,
}

/// Result of parsing command line arguments.
enum CliAction {
    /// Start the controller with the parsed settings.
    Run(Box<RuntimeOptions>),
    RefreshIpCountries,
    ExitSuccess,
}

/// Builds the command-line help message in English.
///
/// # Arguments
///
/// * `aop` - Option provider supplying the core options.
///
/// # Returns
///
/// The formatted help message, extended with the executable-specific options.
fn help_message(aop: Box<dyn ApplicationOptionsProvider>) -> String {
    format!(
        "{}{}",
        application::get_application_help_message(vec![aop]),
        "
  --refresh-ip-countries    Refresh IP-to-country geolocation data and exit"
    )
}

/// Parses supported command line arguments for the backend executable.
///
/// # Errors
/// Returns an error for an unreadable or invalid persisted configuration, an
/// unknown argument, or a missing or invalid command-line option value.
fn parse_runtime_options() -> Result<CliAction> {
    let persisted_options = SrcapyfyApplicationOptions::default().load_file(configuration_path())?;
    let configuration = persisted_options.application_option.clone();
    let options = persisted_options
        .load_args()?
        .with_web_scheme("arachnea-stream");

    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" => {
                println!("{}", help_message(Box::new(options)));
                return Ok(CliAction::ExitSuccess);
            }
            "--refresh-ip-countries" => {
                return Ok(CliAction::RefreshIpCountries);
            }
            "--server-port"
            | "--network"
            | "--entrypoint-root"
            | "--proxy-server-port"
            | "--proxy-enabled"
            | "--proxy-network"
            | "--current-country"
            | "--cache-max-disk-bytes"
            | "--cache-max-memory-bytes"
            | "--cache-block-size"
            | "--chrome-executable" => {
                args.next()
                    .with_context(|| format!("Missing value for `{arg}`"))?;
            }
            // Finder passes this process serial number argument when opening a
            // macOS application bundle. It is not an application option.
            arg if options.application_option.contains_option(arg.to_string()) => {}
            _ => bail!("unknown argument: `{arg}`"),
        }
    }

    Ok(CliAction::Run(Box::new(RuntimeOptions {
        options,
        configuration,
    })))
}

/// Builds the effective application options reported by the administration API.
///
/// # Arguments
/// * `options` - Parsed application options.
/// * `mode` - Active application mode recorded in the settings.
///
/// # Returns
/// The options with the mode applied and a default port when unset.
fn build_admin_runtime_settings(
    options: &SrcapyfyApplicationOptions,
    mode: ApplicationMode,
) -> CoreApplicationOptions {
    let mut settings = options.application_option.clone();
    settings.application_mode = Some(mode);
    settings.server_port = Some(settings.server_port.unwrap_or(DEFAULT_SERVER_PORT));
    settings
}

/// Runs the IP-country geolocation refresh and exits.
///
/// Initialises the scraper aggregator, collects proxy IPs from the dynamic
/// inventory currently in memory and replaces `data/ip-countries.json` with
/// the resolved mappings, including an empty set when no IPs are available.
async fn refresh_ip_countries_cli() -> Result<()> {
    let mut manager = StreamScraper::from_json(None)?;
    let agregator = manager.get_scraper_agregator_mut();

    let config = IpCountryRefreshConfig::default();
    refresh_ip_country_store_from_inventory(agregator, &config).await?;

    Ok(())
}

/// Waits for Ctrl+C or, on Unix, SIGTERM and returns the conventional exit code.
///
/// # Errors
///
/// Returns an error when the operating-system signal listener cannot be installed.
async fn wait_for_termination_signal() -> Result<i32> {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .context("Failed to listen for SIGTERM")?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                result.context("Failed to listen for Ctrl+C")?;
                Ok(130)
            }
            _ = terminate.recv() => Ok(143),
        }
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c()
            .await
            .context("Failed to listen for Ctrl+C")?;
        Ok(130)
    }
}

/// Closes the application-owned Chrome instance before stopping the loopback proxy.
///
/// # Arguments
///
/// * `proxy_runtime` - Shared loopback listener used by the application's clients.
async fn shutdown_runtime(proxy_runtime: &arachnea_proxy::server::LoopbackProxyRuntime) {
    if let Err(error) = arachnea_http::engine::chaser_cf::shutdown_shared_browser().await {
        tracing::warn!(error = %error, "Failed to close the shared chaser-cf browser");
    }
    proxy_runtime.shutdown();
}

/// Starts the configured backend controller and closes runtime helpers on shutdown.
#[tokio::main]
async fn main() -> Result<()> {
    application::configure_application_data_dir_name(env!("ARACHNEA_TAURI_IDENTIFIER"))
        .map_err(anyhow::Error::msg)?;
    arachnea_core::application::application_init();
    arachnea_core::logger::set_default_log_level_debug!(INFO);
    StreamScraper::init_sub_logger_levels();
    arachnea_core::logger::init_logger();

    let (mut options, configuration) = match parse_runtime_options() {
        Ok(CliAction::Run(runtime)) => {
            let RuntimeOptions {
                options,
                configuration,
            } = *runtime;
            (options, configuration)
        }
        Ok(CliAction::RefreshIpCountries) => {
            return refresh_ip_countries_cli().await;
        }
        Ok(CliAction::ExitSuccess) => return Ok(()),
        Err(error) => {
            eprintln!("Error: {error}\n");
            eprintln!(
                "{}",
                help_message(Box::new(CoreApplicationOptions::default()))
            );
            return Err(error);
        }
    };

    let profile_stores =
        arachnea_stream::profiles::ProfileStores::open(application::get_application_data_path(""))?;
    let profile_coordinator =
        arachnea_stream::profiles::ProfileCoordinator::new(profile_stores.clone());
    profile_coordinator.verify().await?;
    let accounts = Arc::new(arachnea_stream::profiles::accounts::AccountService::new(
        &profile_stores,
        profile_coordinator.clone(),
        &application::get_application_data_path(""),
    )?);

    // Service credentials are stored encrypted (per-field AES-256-GCM) in the
    // typed `arachnea-services` SQLite store; the activation overrides,
    // Cloudflare sessions and proxy inventory live in the same typed stores.
    let stores = arachnea_stream::stream_scraper::sqlite_application_stores(
        application::get_application_data_path(""),
    )?;
    let typed_credentials_store = Arc::new(TypedServiceCredentialsStore::new(
        Arc::clone(&stores.source_enabled),
        DEFAULT_SERVER_CREDENTIALS_KEY,
        arachnea_stream::stream_scraper::STREAM_SERVICE_GROUP_NAME,
    ));
    let credentials_store: Arc<dyn CredentialsStore> = typed_credentials_store.clone();

    // The controller macro treats a `None` application mode as server mode.
    let effective_mode = options
        .application_option
        .application_mode
        .unwrap_or_default();

    let mut build_options = StreamScraperBuildOptions::new(credentials_store, stores.clone());
    build_options.proxy_runtime = Arc::new(arachnea_proxy::server::LoopbackProxyRuntime::default());
    let (proxy_settings, proxy_keys) = arachnea_scrapyfy::scrapyfy::proxy_settings::configuration(
        &configuration,
        &options.cli_proxy,
    )?;
    build_options
        .proxy_runtime
        .configure(proxy_settings, proxy_keys)
        .await?;
    let runtime_options = ScraperRuntimeOptions {
        cache_config: options
            .scraper_cache_config()
            .context("Invalid cache sizing command-line options")?,
    };
    let chrome_executable = resolve_chrome_executable(
        options
            .chrome_executable
            .as_deref()
            .unwrap_or(DEFAULT_CHROME_EXECUTABLE_PATTERN),
    )
    .context("Invalid `--chrome-executable` option")?;
    if chrome_executable.is_none() {
        tracing::warn!(
            pattern = options
                .chrome_executable
                .as_deref()
                .unwrap_or(DEFAULT_CHROME_EXECUTABLE_PATTERN),
            "Configured browser executable was not found; falling back to CHROME_BIN and system Chrome detection"
        );
    }
    arachnea_scrapyfy::set_chrome_executable(chrome_executable);

    let reloadable = ReloadableStreamScraper::new(build_options, runtime_options)?;
    if let Some(current_country) = &options.current_country {
        reloadable.set_current_country(current_country).await;
    }
    reloadable
        .current()
        .proxy_handle()
        .start_proxy_server()
        .await?;

    let admin_runtime_settings = build_admin_runtime_settings(&options, effective_mode);

    // Mount the administration bundle below the application root (`/admin/`),
    // in both server and desktop backends.
    options
        .application_option
        .web_mount_paths
        .push("admin".to_string());

    // Wire the server tray "Reload configuration" action to Scrapyfy's shared
    // coordinator. The coordinator exists only after the administration service
    // has been registered, so the callback resolves it through a late slot.
    let late_reload: Arc<std::sync::OnceLock<Arc<ReloadCoordinator>>> =
        Arc::new(std::sync::OnceLock::new());
    let late_reload_callback = Arc::clone(&late_reload);
    let reload_configuration: Arc<dyn Fn() -> String + Send + Sync> =
        Arc::new(move || match late_reload_callback.get() {
            Some(coordinator) => {
                match coordinator.reload_all_and_apply_server_settings_blocking() {
                    Ok(summary) => summary.log_summary(),
                    Err(error) => format!("Reload failed: {error}"),
                }
            }
            None => "Reload unavailable: administration not initialized yet".to_string(),
        });
    options.application_option.reload_configuration = Some(reload_configuration);

    // Command-line overrides of the dynamic server settings, captured before
    // the application options are moved into the controller constructor.
    let cli_options = options.application_option.clone();
    // Command-line-pinned scraper overrides, captured before the application
    // options field is moved into the controller constructor.
    let cli_scraper = options.cli_scraper_settings().clone();
    let cli_proxy = options.cli_proxy.clone();

    let mut controler = arachnea_core::create_application_controler!(options.application_option);
    let reloadable = {
        let mut protected = arachnea_stream::profiles::accounts::guard::ContentController {
            inner: controler.as_mut(),
            accounts: accounts.clone(),
        };
        reloadable.register_service(&mut protected)
    };

    // Hot application of server settings is owned by Core's REST supervisor;
    // Core's factory combines the shared persisted configuration reader
    // with the command-line overrides.
    let rest_server_handle = controler.rest_server_handle();
    let adapter = Arc::new(
        ScrapyfyAdminRuntimeAdapter::new(
            configuration.clone(),
            configuration_path(),
            typed_credentials_store,
            Arc::clone(&reloadable),
            rest_server_handle.clone(),
        )
        .with_proxy_cli(cli_proxy),
    );
    if let Some(rest_server) = &rest_server_handle {
        let configuration = adapter.configuration();
        let persisted: Arc<dyn Fn() -> Option<CoreApplicationOptions> + Send + Sync> =
            Arc::new(move || configuration.read().ok().map(|config| config.clone()));
        rest_server.set_settings_source(arachnea_core::controler::rest_settings_source(
            persisted,
            cli_options,
        ));
    }

    let active_scraper = reloadable.current();
    let admin_state = register_admin_service(
        admin_runtime_settings,
        active_scraper.scraper_agregator(),
        Arc::clone(&stores.source_enabled),
        adapter,
        cli_scraper,
        controler.as_mut(),
    )?;
    arachnea_stream::profiles::accounts::routes::register(
        controler.as_mut(),
        accounts.clone(),
        admin_state.state.clone(),
    );
    arachnea_stream::profiles::routes::register(
        controler.as_mut(),
        accounts,
        profile_coordinator,
        admin_state.state.clone(),
    )?;
    let _ = late_reload.set(admin_state.reload_coordinator);

    let proxy_runtime = reloadable.current().proxy_handle().proxy_runtime();
    let signal_proxy_runtime = proxy_runtime.clone();
    let signal_task = tokio::spawn(async move {
        match wait_for_termination_signal().await {
            Ok(exit_code) => {
                shutdown_runtime(&signal_proxy_runtime).await;
                std::process::exit(exit_code);
            }
            Err(error) => {
                tracing::error!(error = %error, "Failed to install shutdown signal handlers")
            }
        }
    });

    controler.launch();
    shutdown_runtime(&proxy_runtime).await;
    signal_task.abort();

    Ok(())
}
