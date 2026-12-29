//! Microsoft device authorization and Minecraft entitlement checks.
//! Only the platform credential vault holds refresh and access tokens.
use crate::{config::Account, download};
use anyhow::{anyhow, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEVICE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";
const VAULT: &str = "io.masato.clickandplay.minecraft";

#[derive(Clone, Deserialize)]
pub struct DeviceCode {
    device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    expires_in: u64,
    #[serde(default = "poll_seconds")]
    interval: u64,
}
fn poll_seconds() -> u64 {
    5
}

#[derive(Deserialize)]
struct MsToken {
    access_token: String,
    refresh_token: Option<String>,
}
#[derive(Deserialize)]
struct McToken {
    access_token: String,
    expires_in: u64,
}

/// No Debug implementation: credentials must not end up in diagnostics.
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub account: Account,
    pub access_token: String,
    refresh_token: String,
    client_id: String,
    pub xuid: String,
    expires_at: u64,
}
impl Session {
    pub fn client_id(&self) -> &str {
        &self.client_id
    }
    pub fn valid(&self) -> bool {
        self.expires_at > now().saturating_add(30)
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn entry(uuid: &str) -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(VAULT, uuid)?)
}
fn save(session: &Session) -> Result<()> {
    entry(&session.account.uuid)?
        .set_password(&serde_json::to_string(session)?)
        .context("Unable to save login in the OS credential vault")
}
fn load(uuid: &str) -> Result<Session> {
    let session: Session = serde_json::from_str(
        &entry(uuid)?
            .get_password()
            .context("No saved login; sign in again")?,
    )?;
    ensure!(
        session.account.uuid == uuid,
        "Stored account does not match"
    );
    Ok(session)
}
pub fn forget(uuid: &str) -> Result<()> {
    match entry(uuid)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e).context("Could not remove the saved login"),
    }
}

fn check_client_id(id: &str) -> Result<()> {
    ensure!(
        id.len() == 36 && id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-'),
        "Configure an approved Microsoft application (public client ID) in Accounts first"
    );
    Ok(())
}
pub fn begin(client_id: &str) -> Result<DeviceCode> {
    check_client_id(client_id)?;
    let agent = download::agent_builder().redirects(0).build();
    let code: DeviceCode = agent
        .post(DEVICE_URL)
        .send_form(&[("client_id", client_id), ("scope", SCOPE)])
        .map_err(|e| status_error("Microsoft device authorization", e))?
        .into_json()?;
    ensure!(
        code.verification_uri.starts_with("https://"),
        "Invalid Microsoft verification link"
    );
    Ok(code)
}
fn status_error(stage: &str, err: ureq::Error) -> anyhow::Error {
    // Do not include OAuth response bodies, request payloads or credentials.
    match err {
        ureq::Error::Status(code, _) => {
            anyhow!("{stage} failed (HTTP {code}). Verify the application and account permissions.")
        }
        ureq::Error::Transport(_) => anyhow!("{stage}: network unavailable"),
    }
}
fn post(agent: &ureq::Agent, url: &str, body: Value, stage: &str) -> Result<Value> {
    Ok(agent
        .post(url)
        .send_json(body)
        .map_err(|e| status_error(stage, e))?
        .into_json()?)
}
fn string_at(value: &Value, pointer: &str) -> Result<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .context("Unexpected authentication response")
}

/// Poll only while the user is actively authorizing. The device code is never persisted.
pub fn finish(
    client_id: &str,
    code: DeviceCode,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<Account> {
    check_client_id(client_id)?;
    let agent = download::agent_builder().redirects(0).build();
    let started = std::time::Instant::now();
    let mut interval = code.interval.max(5);
    let ms = loop {
        ensure!(
            !cancelled.load(std::sync::atomic::Ordering::Relaxed),
            "Sign-in cancelled"
        );
        ensure!(
            started.elapsed().as_secs() < code.expires_in,
            "Sign-in code expired"
        );
        for _ in 0..interval {
            std::thread::sleep(Duration::from_secs(1));
            ensure!(
                !cancelled.load(std::sync::atomic::Ordering::Relaxed),
                "Sign-in cancelled"
            );
        }
        ensure!(
            started.elapsed().as_secs() < code.expires_in,
            "Sign-in code expired"
        );
        match agent.post(TOKEN_URL).send_form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", client_id),
            ("device_code", &code.device_code),
        ]) {
            Ok(r) => break r.into_json::<MsToken>()?,
            Err(ureq::Error::Status(_, r)) => {
                let v: Value = r.into_json().unwrap_or_default();
                match v["error"].as_str().unwrap_or("") {
                    "authorization_pending" => {}
                    "slow_down" => interval += 5,
                    "authorization_declined" | "access_denied" => {
                        return Err(anyhow!("Sign-in declined"))
                    }
                    "expired_token" => return Err(anyhow!("Sign-in code expired")),
                    _ => {
                        return Err(anyhow!(
                        "Microsoft rejected the sign-in request; check application configuration"
                    ))
                    }
                }
            }
            Err(e) => return Err(status_error("Microsoft sign-in", e)),
        }
    };
    let refresh = ms
        .refresh_token
        .context("Microsoft did not issue a refresh token")?;
    let session = exchange(&agent, client_id, &ms.access_token, refresh)?;
    ensure!(
        !cancelled.load(std::sync::atomic::Ordering::Relaxed),
        "Sign-in cancelled"
    );
    save(&session)?;
    Ok(session.account)
}

fn exchange(
    agent: &ureq::Agent,
    client_id: &str,
    ms_access: &str,
    refresh: String,
) -> Result<Session> {
    let xbl = post(
        agent,
        "https://user.auth.xboxlive.com/user/authenticate",
        json!({"Properties":{"AuthMethod":"RPS","SiteName":"user.auth.xboxlive.com","RpsTicket":format!("d={ms_access}")},
            "RelyingParty":"http://auth.xboxlive.com","TokenType":"JWT"}),
        "Xbox Live sign-in",
    )?;
    let xbl_token = string_at(&xbl, "/Token")?;
    let xsts = post(
        agent,
        "https://xsts.auth.xboxlive.com/xsts/authorize",
        json!({"Properties":{"SandboxId":"RETAIL","UserTokens":[xbl_token]},
            "RelyingParty":"rp://api.minecraftservices.com/","TokenType":"JWT"}),
        "Xbox account authorization (check family/account permissions)",
    )?;
    let token = string_at(&xsts, "/Token")?;
    let uhs = string_at(&xsts, "/DisplayClaims/xui/0/uhs")?;
    let xuid = xsts
        .pointer("/DisplayClaims/xui/0/xid")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let mc = post(
        agent,
        "https://api.minecraftservices.com/authentication/login_with_xbox",
        json!({"identityToken":format!("XBL3.0 x={uhs};{token}")}),
        "Minecraft sign-in",
    )?;
    let mc: McToken = serde_json::from_value(mc)?;
    let bearer = format!("Bearer {}", mc.access_token);
    let entitlements: Value = agent
        .get("https://api.minecraftservices.com/entitlements/mcstore")
        .set("Authorization", &bearer)
        .call()
        .map_err(|e| status_error("Ownership verification", e))?
        .into_json()?;
    let owns = entitlements["items"].as_array().is_some_and(|items| {
        items.iter().any(|item| {
            matches!(
                item["name"].as_str(),
                Some("game_minecraft" | "product_minecraft")
            )
        })
    });
    ensure!(
        owns,
        "This Microsoft account does not have a verified Minecraft Java entitlement"
    );
    let profile: Value = agent
        .get("https://api.minecraftservices.com/minecraft/profile")
        .set("Authorization", &bearer)
        .call()
        .map_err(|e| status_error("Minecraft profile", e))?
        .into_json()?;
    let account = Account {
        uuid: string_at(&profile, "/id")?,
        name: string_at(&profile, "/name")?,
    };
    ensure!(
        account.uuid.len() == 32 && account.uuid.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid Minecraft profile ID"
    );
    Ok(Session {
        account,
        access_token: mc.access_token,
        refresh_token: refresh,
        client_id: client_id.to_owned(),
        xuid,
        expires_at: now().saturating_add(mc.expires_in),
    })
}

/// Obtain a valid previously verified session; refresh and recheck entitlement when online.
/// If there is a transport failure only, a still-valid cached token can be used.
/// Expired tokens, revoked entitlements and rejected authorizations never enable launch.
pub fn session(account: &Account) -> Result<Session> {
    let cached = load(&account.uuid)?;
    let agent = download::agent_builder().redirects(0).build();
    match agent.post(TOKEN_URL).send_form(&[
        ("client_id", &cached.client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", &cached.refresh_token),
        ("scope", SCOPE),
    ]) {
        Ok(response) => {
            let ms: MsToken = response.into_json()?;
            let fresh = exchange(
                &agent,
                &cached.client_id,
                &ms.access_token,
                ms.refresh_token.unwrap_or(cached.refresh_token),
            )?;
            ensure!(
                fresh.account.uuid == account.uuid,
                "Microsoft login resolved to a different Minecraft profile"
            );
            save(&fresh)?;
            Ok(fresh)
        }
        Err(ureq::Error::Transport(_)) if cached.expires_at > now().saturating_add(60) => {
            Ok(cached)
        }
        Err(e) => Err(status_error(
            "Session refresh (sign in again if required)",
            e,
        )),
    }
}
