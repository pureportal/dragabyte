use pureportal_billing::catalog::{self, Channel, ChannelOffer, Plan};
use pureportal_billing::{
    Environment, FileCredentialStore, HubClient, LicenceClient, LicenceClientConfig, LicenceState,
    DEFAULT_HUB_URL, DESKTOP_REFRESH_INTERVAL,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_opener::OpenerExt;

pub const SLUG: &str = "dragabyte";
const RESTORE_POLL_INTERVAL: Duration = Duration::from_secs(10);
const RESTORE_POLL_TIMEOUT: Duration = Duration::from_secs(120);
const STEAM_LICENSES_URL: &str = "https://store.steampowered.com/account/licenses/";

pub type Licence = Arc<LicenceClient>;

pub fn channel() -> Channel {
    if cfg!(feature = "steam") {
        Channel::Steam
    } else if cfg!(feature = "msstore") {
        Channel::Msstore
    } else {
        Channel::Web
    }
}

fn hub_url() -> &'static str {
    option_env!("PUREPORTAL_ACCOUNT_URL").unwrap_or(DEFAULT_HUB_URL)
}

fn environment() -> Environment {
    match option_env!("PUREPORTAL_ACCOUNT_ENV") {
        Some("test") => Environment::Test,
        _ => Environment::Live,
    }
}

fn device_name(app_name: &str) -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| app_name.to_owned())
}

pub fn licence_client(data_dir: &Path) -> Result<LicenceClient, String> {
    let app = catalog::app(SLUG).ok_or("The billing catalogue does not list Dragabyte.")?;
    let mut config = LicenceClientConfig::new(
        app,
        device_name(&app.name),
        channel(),
        environment(),
        Arc::new(FileCredentialStore::in_data_dir(data_dir)),
    )
    .map_err(|error| error.to_string())?;
    config.hub = HubClient::new(hub_url()).map_err(|error| error.to_string())?;
    LicenceClient::new(config).map_err(|error| error.to_string())
}

pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?;
    let licence: Licence = Arc::new(licence_client(&data_dir)?);
    #[cfg(feature = "steam")]
    app.plugin(
        tauri_plugin_pureportal_steam::init(
            steamworks::Client::init().map_err(|error| error.to_string())?,
            Arc::clone(&licence),
        )
        .map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    app.manage(Arc::clone(&licence));
    tauri::async_runtime::spawn(async move {
        loop {
            if licence.stored().is_ok_and(|stored| stored.is_some()) {
                if let Err(error) = licence.refresh().await {
                    eprintln!("[plan] licence refresh failed: {error}");
                }
            }
            tokio::time::sleep(DESKTOP_REFRESH_INTERVAL).await;
        }
    });
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    plan: Plan,
    entitlements: Vec<String>,
    channel: Channel,
    subscription: bool,
    offers: Vec<ChannelOffer>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlanLink {
    Manage,
    Cancel,
    Terms,
    Privacy,
    Eula,
    DeleteAccount,
    Product,
}

impl PlanLink {
    fn url(self) -> String {
        let hub = hub_url();
        match self {
            PlanLink::Manage if channel() == Channel::Steam => STEAM_LICENSES_URL.to_owned(),
            PlanLink::Manage => format!("{hub}/apps/{SLUG}"),
            PlanLink::Cancel => format!("{hub}/cancel"),
            PlanLink::Terms => format!("{hub}/legal/terms/{SLUG}"),
            PlanLink::Privacy => format!("{hub}/legal/privacy/{SLUG}"),
            PlanLink::Eula => format!("{hub}/legal/eula/{SLUG}"),
            PlanLink::DeleteAccount => format!("{hub}/legal/delete-account/{SLUG}"),
            PlanLink::Product => format!("{hub}/legal/product/{SLUG}"),
        }
    }
}

fn offers(licence: &LicenceClient) -> Vec<ChannelOffer> {
    #[cfg(feature = "steam")]
    {
        tauri_plugin_pureportal_steam::pureportal_steam::steam_offers(licence.app())
            .into_iter()
            .cloned()
            .collect()
    }
    #[cfg(not(feature = "steam"))]
    {
        licence.app().offers(licence.channel()).to_vec()
    }
}

fn plan_view(licence: &LicenceClient, state: LicenceState) -> PlanView {
    let subscription = state
        .claims
        .as_ref()
        .is_some_and(|claims| claims.paid_through.is_some());
    PlanView {
        plan: state.snapshot.plan,
        entitlements: state.snapshot.entitlements,
        channel: licence.channel(),
        subscription,
        offers: offers(licence),
    }
}

fn current(licence: &LicenceClient) -> Result<PlanView, String> {
    Ok(plan_view(
        licence,
        licence.current().map_err(|error| error.to_string())?,
    ))
}

pub fn require(licence: &LicenceClient, entitlement: &str) -> Result<(), String> {
    licence
        .current()
        .map_err(|error| error.to_string())?
        .snapshot
        .require(entitlement)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn plan_state(licence: State<'_, Licence>) -> Result<PlanView, String> {
    current(&licence)
}

#[tauri::command]
pub async fn plan_refresh(licence: State<'_, Licence>) -> Result<PlanView, String> {
    if licence
        .stored()
        .map_err(|error| error.to_string())?
        .is_some()
    {
        licence.refresh().await.map_err(|error| error.to_string())?;
    }
    current(&licence)
}

#[tauri::command]
pub async fn plan_upgrade<R: Runtime>(
    app: AppHandle<R>,
    licence: State<'_, Licence>,
    offer_id: String,
) -> Result<PlanView, String> {
    #[cfg(feature = "steam")]
    {
        let steam =
            app.state::<Arc<tauri_plugin_pureportal_steam::pureportal_steam::SteamBilling>>();
        steam
            .purchase(&offer_id)
            .await
            .map_err(|error| error.to_string())?;
    }
    #[cfg(not(feature = "steam"))]
    {
        let intent = licence
            .checkout(&offer_id, &PlanLink::Manage.url())
            .await
            .map_err(|error| error.to_string())?;
        app.opener()
            .open_url(&intent.url, None::<&str>)
            .map_err(|error| error.to_string())?;
        licence
            .await_checkout(
                &intent.id,
                pureportal_billing::CHECKOUT_POLL_TIMEOUT,
                pureportal_billing::CHECKOUT_POLL_INTERVAL,
            )
            .await
            .map_err(|error| error.to_string())?;
    }
    current(&licence)
}

#[tauri::command]
pub async fn plan_restore<R: Runtime>(
    app: AppHandle<R>,
    licence: State<'_, Licence>,
) -> Result<PlanView, String> {
    #[cfg(feature = "steam")]
    {
        let steam =
            app.state::<Arc<tauri_plugin_pureportal_steam::pureportal_steam::SteamBilling>>();
        let snapshot = steam.restore().await.map_err(|error| error.to_string())?;
        if snapshot.plan != Plan::Free {
            return current(&licence);
        }
    }
    let link = licence
        .restore(None)
        .await
        .map_err(|error| error.to_string())?;
    app.opener()
        .open_url(&link.url, None::<&str>)
        .map_err(|error| error.to_string())?;
    let deadline = tokio::time::Instant::now() + RESTORE_POLL_TIMEOUT;
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(RESTORE_POLL_INTERVAL).await;
        let state = licence.refresh().await.map_err(|error| error.to_string())?;
        if state.snapshot.plan != Plan::Free {
            break;
        }
    }
    current(&licence)
}

#[tauri::command]
pub fn plan_open<R: Runtime>(app: AppHandle<R>, link: PlanLink) -> Result<(), String> {
    app.opener()
        .open_url(link.url(), None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn write_report(
    licence: State<'_, Licence>,
    path: String,
    contents: String,
) -> Result<(), String> {
    require(&licence, "reports.export")?;
    std::fs::write(path, contents).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
