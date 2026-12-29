//! The server invalidates every grant on confirmation, before its worker
//! removes the account. Only the single-purpose progress token survives.
use crate::backend::{ReplyError, post};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use zeroize::Zeroizing;
#[derive(Deserialize)]
struct Receipt {
    token: String,
}
pub type Token = Zeroizing<String>;

pub async fn begin(client: &tonaris_sync::Client, email: &str) -> Result<Token, String> {
    match post::<Receipt>(client, "/v1/account/deletion", &json!({"email":email})).await {
        Ok(receipt) => Ok(Zeroizing::new(receipt.token)),
        Err(ReplyError::Refused(reason)) => Err(reason),
        Err(ReplyError::Unconfirmed) => {
            Err("Couldn’t confirm deletion. Check your account before trying again.".into())
        }
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Deleting,
    Deleted,
    Failed,
    Unknown,
}
#[derive(Deserialize)]
struct Report {
    status: Status,
}
pub async fn progress(api: &str, token: &Token, retry: bool) -> anyhow::Result<Status> {
    let step = if retry { "retry" } else { "progress" };
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()?;
    Ok(client
        .post(format!("{api}/auth/account-deletion/{step}"))
        .json(&json!({"token":token.as_str()}))
        .send()
        .await?
        .error_for_status()?
        .json::<Report>()
        .await?
        .status)
}
