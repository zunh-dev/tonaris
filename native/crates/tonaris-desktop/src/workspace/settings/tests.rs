use super::super::tests::{demo_window, take_edits};
use super::*;
use crate::backend::read;
use anyhow::{Context as _, Error, Result};
use gpui_kit::{TestAppContext, test::TestWindowExt as _};
use std::path::Path;

async fn send(call: Call, api: &Client) -> Result<Value> {
    call.send(api)
        .await
        .map_err(Error::msg)
        .with_context(|| call.path)
}
async fn edit(api: &Client, name: &str, args: Value) -> Result<()> {
    sharing::online(api, name, args)
        .await
        .map_err(Error::msg)
        .with_context(|| name.to_owned())?;
    Ok(())
}
async fn admin_checks(
    admin: &Client,
    api: &Client,
    who: &wire::Account,
    setup: &Value,
) -> Result<()> {
    let base = "/v1/admin/admissions";
    assert!(read::<wire::Admissions>(api, base).await.is_err());
    let admissions: wire::Admissions = read(admin, base).await?;
    for paused in [!admissions.paused, admissions.paused] {
        let update = Call::new(
            Method::PUT,
            format!("{base}/paused"),
            json!({"paused":paused}),
            "",
        );
        assert_eq!(send(update, admin).await?["paused"], paused);
    }
    let invites = format!("{base}/invitations");
    let issued = send(
        Call::post(&invites, json!({"email":setup["invitee"]}), ""),
        admin,
    )
    .await?;
    let id = issued["id"].as_str().context("missing admission")?;
    for step in ["resend", "revoke"] {
        send(
            Call::post(format!("{invites}/{id}/{step}"), json!({}), ""),
            admin,
        )
        .await?;
    }
    let members: wire::Members = read(admin, "/v1/admin/members").await?;
    assert!(members.members.iter().any(|m| m.id == who.id));
    let path = format!("/v1/admin/members/{}/recovery", who.id);
    send(Call::post(&path,json!({"newEmail":setup["recovery"],"reason":"Confirmed in isolated account test","disconnectConnections":false}),""),admin).await?;
    send(Call::remove(path, ""), admin).await?;
    Area::Operations.read(admin).await?;
    send(
        Call::post("/v1/admin/operations/test-error", json!({}), ""),
        admin,
    )
    .await?;
    Ok(())
}
async fn review_checks(api: &Client, setup: &Value) -> Result<()> {
    let approval = setup["approvalId"].as_str().context("approval")?;
    let proposal = setup["proposalId"].as_str().context("proposal")?;
    let Content::Connections(connections, q) = Area::Connections.read(api).await? else {
        anyhow::bail!("connections")
    };
    assert!(q.approvals.iter().any(|a| a.id == approval));
    let Content::Approval(a) = Area::Approval(approval.into()).read(api).await? else {
        anyhow::bail!("approval")
    };
    assert!(
        reviews::scope_lines(&a.scope)
            .iter()
            .any(|s| s.contains("Native review"))
    );
    let decide = Call::post(
        format!("/v1/approvals/{approval}/decision"),
        json!({"decision":"approve"}),
        "",
    );
    assert_eq!(send(decide, api).await?["state"], "approved");
    let Content::Proposal(p) = Area::Proposal(proposal.into()).read(api).await? else {
        anyhow::bail!("proposal")
    };
    assert!(!reviews::complete(&p, &BTreeSet::from([2])));
    assert!(reviews::complete(&p, &BTreeSet::from([1])));
    let choose = Call::post(
        format!("/v1/proposals/{proposal}/decision"),
        json!({"decision":"apply","selected":[1]}),
        "",
    );
    let result = send(choose, api).await?;
    assert_eq!(result["state"], "finished");
    assert_eq!(result["items"][0]["outcome"], "Saved");
    let connection = connections
        .iter()
        .find(|c| c.client_name.as_deref() == Some("E2E Client"))
        .context("connection")?;
    send(
        Call::remove(format!("/v1/connections/{}", connection.id), ""),
        api,
    )
    .await?;
    let remaining = read::<Vec<wire::Connection>>(api, "/v1/connections").await?;
    assert_eq!(remaining.len(), 0);
    Ok(())
}

pub async fn live(
    api: &Client,
    admin: &Client,
    browser: &reqwest::Client,
    dir: &Path,
) -> Result<()> {
    let album = super::super::capture::id().map_err(Error::msg)?;
    edit(api,"album.create",json!({"id":album,"title":"Native review","artistCredit":"Someone","originalYear":1959,"releaseType":"album","isLive":false,"recordingYearStart":null,"recordingYearEnd":null,"artworkUrl":null})).await?;
    let setup: Value = browser
        .post("http://localhost/prepare")
        .body(album.clone())
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    review_checks(api, &setup).await?;
    edit(
        api,
        "account.setDisplayName",
        json!({"displayName":"Robin"}),
    )
    .await?;
    edit(api, "account.setAvatarColor", json!({"avatarHue":210})).await?;
    edit(api, "account.setAbout", json!({"about":"Collector"})).await?;
    edit(api, "account.setFavorites", json!({"albumIds":[album]})).await?;
    let profile = profile::Profile::read(api).await?;
    assert_eq!(profile.me.about.as_deref(), Some("Collector"));
    assert_eq!(profile.me.avatar_hue, Some(210));
    assert_eq!(profile.favorites.favorites[0].album_id, album);
    download::save(api, &dir.join("collection.zip"), |_| {})
        .await
        .map_err(Error::msg)?;
    admin_checks(admin, api, &profile.me, &setup).await?;
    let Content::Account(_, keys, _) = Area::Account.read(api).await? else {
        anyhow::bail!("no account")
    };
    let path = format!(
        "/v1/account/passkeys/{}",
        keys.first().context("passkey")?.id
    );
    let renamed = send(
        Call::new(Method::PATCH, &path, json!({"name":"Mac"}), ""),
        api,
    )
    .await?;
    assert_eq!(renamed["name"], "Mac");
    send(Call::remove(path, ""), api).await?;
    let change = "/v1/account/email-change";
    send(Call::post(change, json!({"newEmail":setup["to"]}), ""), api).await?;
    for (step, expected) in [("current", "new"), ("new", "done")] {
        let code = browser
            .post(format!("http://localhost/{step}"))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let verified = send(
            Call::post(format!("{change}/verify"), json!({"code":code}), ""),
            api,
        )
        .await?;
        assert_eq!(verified["stage"], expected);
    }
    assert_eq!(
        setup["to"],
        read::<wire::Account>(api, "/v1/me").await?.email
    );
    Ok(())
}

#[gpui_kit::test]
fn settings_shortcuts(cx: &mut TestAppContext) {
    let result = exercise(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn exercise(cx: &mut TestAppContext) -> Result<()> {
    let (shell, window, mut events) = demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| v.go("settings", w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> Result<()> {
        w.render_frame(cx);
        w.click("layout-Gatefold", cx);
        let edits = take_edits(&mut events)?;
        assert_eq!(json!(edits[0])["args"]["gatefold"], true);
        assert!(w.find_all("Creator Admin").is_empty());
        shell.update(cx, |v, cx| v.select_area(Area::Admissions, w, cx));
        assert_eq!(shell.read(cx).settings.area, Some(Area::Preferences));
        w.press("ctrl-2", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).settings.area, Some(Area::Profile));
        let account = serde_json::from_value(json!({"id":"member",
            "email":"a@example.test","avatarHue":null,"displayName":"Owner",
            "termsAgreed":true,"role":"user","about":null}))?;
        let profile = profile::Profile {
            me: account,
            sharing: true,
            favorites: wire::Favorites { favorites: vec![] },
        };
        assert!(profile::changes(&profile, "", "", None).is_err());
        assert!(profile::changes(&profile, "Robin", "", Some(60)).is_ok());
        let scope = serde_json::from_value(json!({"operation":"delete_albums",
            "albums":[{"id":"x","title":"My album","artist":"My artist",
            "lists":[{"id":"y","name":"My list"}]}],
            "recoverableDays":30,"sharing":[{"kind":"person","id":"p","name":"Maya",
            "pending":false,"via":{"id":"y","name":"My list"}}]}))?;
        let summary = reviews::scope_lines(&scope).join(" ");
        for key in ["My album", "My artist", "My list", "Maya", "30 days"] {
            assert!(summary.contains(key));
        }
        Ok(())
    })??;
    Ok(())
}
