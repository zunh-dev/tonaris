use super::super::tests::{demo_window, take_edits};
use super::*;
use crate::backend::read;
use anyhow::{Context as _, Error, Result};
use gpui_kit::Focusable as _;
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
fn service_drag_and_keyboard_reorder(cx: &mut TestAppContext) {
    let result = check_service_order(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_service_order(cx: &mut TestAppContext) -> Result<()> {
    let (shell, window, mut events) = super::super::tests::demo_window_at(cx, false, 1100., 1550.)?;
    cx.update_window(window, |_, w, cx| {
        shell.update(cx, |v, cx| v.go("settings", w, cx));
    })?;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> Result<()> {
        w.render_frame(cx);
        let defaults = &shell.read(cx).page.as_ref().context("settings")?.defaults;
        let current: Vec<wire::Service> =
            serde_json::from_value(defaults["serviceOrder"].clone()).unwrap_or_default();
        let services = tonaris_sync::core::links::services_in_order(&current);
        let first = services[0].as_str();
        let third = services[2].as_str();
        w.drag_to(format!("drag-{first}"), format!("service-{third}"), cx);
        let edits = take_edits(&mut events)?;
        let order = &json!(edits[0])["args"]["serviceOrder"];
        assert_eq!(order[0], services[1].as_str());
        assert_eq!(order[1], third);
        assert_eq!(order[2], first);
        w.click(format!("move-{third}-up"), cx);
        let _ = take_edits(&mut events)?;
        w.render_frame(cx);
        w.press("alt-down", cx);
        let edits = take_edits(&mut events)?;
        let order = &json!(edits[0])["args"]["serviceOrder"];
        assert_eq!(order[3], third);
        Ok(())
    })?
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
        let text = "a".repeat(158) + "  b";
        assert_eq!(
            profile::changes(&profile, "Owner", &text, None).map_err(Error::msg)?[0].1["about"],
            "a".repeat(158) + " b"
        );
        let scope = serde_json::from_value(json!({"operation":"delete_albums",
            "albums":[{"id":"x","title":"My album","artist":"My artist",
            "lists":[{"id":"y","name":"My list"}]}],
            "recoverableDays":30,"sharing":[{"kind":"person","id":"p","name":"Maya",
            "pending":false,"via":{"id":"y","name":"My list"}}]}))?;
        let summary = reviews::scope_lines(&scope).join(" ");
        for key in ["My album", "My artist", "My list", "Maya", "30 days"] {
            assert!(summary.contains(key));
        }
        shell.update(cx, |v, cx| {
            v.library.demo = None;
            v.settings.data = Some(Content::Profile(profile));
            v.settings.primary.read(cx).focus_handle(cx).focus(w, cx);
        });
        w.render_frame(cx);
        w.input("vce", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).settings.value(cx), "vce");
        assert!(shell.read(cx).dialog.is_none());
        assert!(shell.read(cx).settings.has_profile_draft(cx));
        let approval: wire::Approval = serde_json::from_value(json!({
            "id":"a", "clientName":"Client","state":"pending","scope":scope, "decidedAt":null,
            "summary":"Delete one album","consequences":["Move to Trash"],
            "expiresAt":"2099-01-01T00:00:00Z"
        }))?;
        shell.update(cx, |v, cx| {
            v.select_area(Area::Approval("a".into()), w, cx);
            v.settings.data = Some(Content::Approval(Box::new(approval)));
        });
        Ok(())
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| -> Result<()> {
        w.render_frame(cx);
        assert_eq!(w.find_all("scope-0").len(), 1);
        assert_eq!(w.find_all("Approve").len(), 1);
        shell.update(cx, |v, cx| {
            if let Some(Content::Approval(a)) = &mut v.settings.data {
                a.expires_at = "2020-01-01T00:00:00Z".into();
                cx.notify();
            }
        });
        w.render_frame(cx);
        assert!(w.find_all("Approve").is_empty());
        assert!(w.find_all("Decline").is_empty());
        deletion_confirmation(&shell, w, cx)?;
        Ok(())
    })??;
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_all("permanent-delete").len(), 1);
    })?;
    Ok(())
}
fn deletion_confirmation(shell: &Entity<Workspace>, w: &mut Window, cx: &mut App) -> Result<()> {
    let me = serde_json::from_value(
        json!({"id":"member","email":"a@example.test","avatarHue":null,
    "displayName":"Owner","termsAgreed":true,"role":"user","about":null}),
    )?;
    shell.update(cx, |v, cx| {
        v.select_area(Area::Account, w, cx);
        v.settings.data = Some(Content::Account(
            me,
            vec![],
            wire::EmailChange { change: None },
        ));
        v.settings.form = Form::Delete;
        v.settings.secondary = input("A@EXAMPLE.TEST".into(), w, cx);
    });
    Ok(())
}
