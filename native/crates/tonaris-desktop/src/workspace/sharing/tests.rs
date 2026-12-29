use super::*;
use anyhow::{Context as _, Result};
use gpui_kit::{TestAppContext, test::TestWindowExt as _};
use tokio::time::{Duration, timeout};
use tonaris_sync::{Access, Client, Paths, Session, Stage, Status, Store};
const LIMIT: Duration = Duration::from_secs(12);
fn key() -> Result<String> {
    id().map_err(anyhow::Error::msg)
}
async fn send(api: &Client, name: &str, args: Value) -> Result<Value> {
    online(api, name, args)
        .await
        .map_err(anyhow::Error::msg)
        .with_context(|| name.to_owned())
}
async fn wait(
    s: &Session,
    check: impl Fn(&tonaris_sync::CollectionSnapshot) -> bool + Send + Sync,
) -> Result<()> {
    let mut watch = s.subscribe();
    timeout(LIMIT, watch.wait_for(|copy| check(copy)))
        .await
        .with_context(|| {
            let copy = s.snapshot();
            format!(
                "status {:?}, access {:?}, seq {:?}, stages {:?}",
                copy.status,
                copy.access,
                copy.seq,
                copy.saves()
                    .map(|r| r.iter().map(|s| s.stage).collect::<Vec<_>>())
            )
        })??;
    Ok(())
}
async fn edit(session: &Session, name: &str, args: Value, base: Option<Value>) -> Result<()> {
    let op = if let Some(base) = base {
        super::super::page::edit(name, args, base).context("invalid edit")?
    } else {
        command(name, args).map_err(anyhow::Error::msg)?
    };
    let id = op.mutation_id.clone();
    session.local(move |s| s.enqueue(&[op])).await?;
    wait(session, |s| {
        s.saves().is_ok_and(|saves| {
            saves.iter().all(|r| {
                r.mutation.mutation_id != id
                    || !matches!(
                        r.stage,
                        Stage::Pending | Stage::Waiting | Stage::Unconfirmed
                    )
            })
        })
    })
    .await
    .context("editor mutation")?;
    if let Some(item) = session
        .snapshot()
        .saves()?
        .iter()
        .find(|r| r.mutation.mutation_id == id)
    {
        assert_eq!(item.stage, Stage::Confirmed, "{name} {:?}", item.outcome);
    }
    Ok(())
}
async fn collaborate(
    api: &Client,
    session: &Session,
    root: &str,
    browser: &reqwest::Client,
) -> Result<()> {
    let list = key()?;
    edit(
        session,
        "container.create",
        json!({"id":list,"parentId":root,"name":"Together","kind":"list"}),
        None,
    )
    .await?;
    let album = key()?;
    edit(session,"album.create",json!({"id":album,"title":"Original recording","artistCredit":"One","originalYear":2005,"releaseType":"album","isLive":false,"recordingYearStart":null,"recordingYearEnd":null,"listId":list}),None).await?;
    browser
        .post("http://localhost/collaboration")
        .body(list.clone())
        .timeout(LIMIT)
        .send()
        .await?
        .error_for_status()?;
    edit(
        session,
        "album.update",
        json!({"id":album,"title":"Edited by collaborator"}),
        Some(json!({"title":"Original recording"})),
    )
    .await?;
    browser
        .post("http://localhost/visible")
        .timeout(LIMIT)
        .send()
        .await?
        .error_for_status()?;
    send(
        api,
        "container.create",
        json!({"id":key()?,"parentId":root,"name":"Live addition","kind":"list"}),
    )
    .await?;
    wait(session, |s| {
        s.all("container")
            .is_ok_and(|rows| rows.iter().any(|r| r["name"] == "Live addition"))
    })
    .await
    .context("owner change")?;
    let removal = command("membership.remove", json!({"listId":list,"albumId":album}))
        .map_err(anyhow::Error::msg)?;
    let receipt = removal.mutation_id.clone();
    session.local(move |s| s.enqueue(&[removal])).await?;
    wait(session, |s| {
        s.record::<Value>("album", &album)
            .is_ok_and(|r| r.is_none())
    })
    .await
    .context("removed last visible entry")?;
    edit(
        session,
        "membership.add",
        json!({"listId":list,"albumId":album,"undoRemovalId":receipt}),
        None,
    )
    .await?;
    wait(session, |s| {
        s.record::<Value>("album", &album)
            .is_ok_and(|r| r.is_some())
    })
    .await
    .context("undo last entry")?;
    let unit = key()?;
    edit(
        session,
        "container.delete",
        json!({"id":list,"unitId":unit}),
        None,
    )
    .await?;
    wait(session, |s| {
        s.record::<Value>("container", &list)
            .is_ok_and(|r| r.is_none())
    })
    .await
    .context("shared deletion")?;
    edit(session, "trash.recover", json!({"unitId":unit}), None).await?;
    wait(session, |s| {
        s.record::<Value>("container", &list)
            .is_ok_and(|r| r.is_some())
    })
    .await
    .context("undo in share")?;
    Ok(())
}
pub async fn live(
    origin: &str,
    owner: &Client,
    peer: &Client,
    browser: &reqwest::Client,
) -> Result<()> {
    let who: tonaris_sync::core::wire::Account = backend::read(peer, "/v1/me").await?;
    let root = key()?;
    send(
        owner,
        "container.create",
        json!({"id":root,"parentId":null,"name":"Collaborate","kind":"folder"}),
    )
    .await?;
    send(
        owner,
        "account.setDisplayName",
        json!({"displayName":"Owner"}),
    )
    .await?;
    let grant = key()?;
    let invite =
        |grant: &str| json!({"containerId":root,"email":who.email,"grantId":grant,"role":"edit"});
    let declined = key()?;
    send(owner, "share.invite", invite(&declined)).await?;
    send(peer, "share.decline", json!({"grantId":declined})).await?;
    send(owner, "share.invite", invite(&grant)).await?;
    let Data::Invitations(rows) = Place::Invitations.read(peer).await? else {
        anyhow::bail!("missing invitations");
    };
    assert!(rows.invitations.iter().any(|r| r.id == grant));
    send(peer, "share.accept", json!({"grantId":grant})).await?;
    let caps: Shared = backend::read(peer, "/v1/shared").await?;
    assert_eq!(caps.scoped_album_delete, Some(true));
    let directory = tempfile::tempdir()?;
    let paths = Paths::at(directory.path(), directory.path(), origin, &who.id)?;
    let session = Session::start(peer.clone(), Store::open(paths, Some(&root))?)?;
    wait(&session, |s| {
        s.status == Status::Live && s.access == Access::Edit
    })
    .await
    .context("open share")?;
    collaborate(owner, &session, &root, browser).await?;
    let Data::Preview(summary) = Place::Copy(root.clone(), "root".into()).read(peer).await? else {
        anyhow::bail!("missing preview");
    };
    assert_eq!(summary.albums, 1);
    let result = send(
        peer,
        "share.copy",
        json!({"containerId":root,"copyId":key()?,"name":"Mine","parentId":null}),
    )
    .await?;
    assert_eq!(result["albums"], 1);
    send(
        owner,
        "share.setRole",
        json!({"grantId":grant,"role":"view"}),
    )
    .await?;
    wait(&session, |s| s.access == Access::View)
        .await
        .context("downgrade")?;
    assert!(session.snapshot().all("field")?.is_empty());
    send(owner, "share.revoke", json!({"grantId":grant})).await?;
    wait(&session, |s| s.access == Access::Lost)
        .await
        .context("lost grant")?;
    session.stop().await;
    // Leave changes the recipient's own reference stream.
    let renewed = key()?;
    send(owner, "share.invite", invite(&renewed)).await?;
    send(peer, "share.accept", json!({"grantId":renewed})).await?;
    send(peer, "share.leave", json!({"containerId":root})).await?;
    let current: Shared = backend::read(peer, "/v1/shared").await?;
    assert!(!current.entries.iter().any(|e| e.container_id == root));
    links_and_people(owner, peer, root, who).await
}
async fn links_and_people(
    owner: &Client,
    peer: &Client,
    root: String,
    who: tonaris_sync::core::wire::Account,
) -> Result<()> {
    send(
        owner,
        "share.setLink",
        json!({"containerId":root,"linkId":key()?,"enabled":true}),
    )
    .await?;
    let Data::Owner(settings, Some(people)) = Place::Owner(root.clone()).read(owner).await? else {
        anyhow::bail!("no sharing details");
    };
    assert!(people.people.iter().any(|p| p.id == who.id));
    let url = settings.link.context("no guest link")?.url;
    let token = super::shared::token(&url).context("invalid token")?;
    send(peer, "share.saveLink", json!({"token":token})).await?;
    let Data::Shared(index) = Place::Shared.read(peer).await? else {
        anyhow::bail!("missing reference");
    };
    assert!(
        index
            .entries
            .iter()
            .any(|r| r.container_id == root && r.via.link)
    );
    send(peer, "share.removeReference", json!({"containerId":root})).await?;
    send(
        owner,
        "share.setLink",
        json!({"containerId":root,"linkId":key()?,"enabled":false}),
    )
    .await?;
    let again = key()?;
    send(
        owner,
        "share.invite",
        json!({"containerId":root,"grantId":again,"personId":who.id,"role":"view"}),
    )
    .await?;
    let Data::Profile(profile) = Place::Profile(who.id.clone()).read(owner).await? else {
        anyhow::bail!("missing profile")
    };
    assert!(profile.yours.iter().any(|e| e.grant_id == again));
    send(owner, "share.revokePerson", json!({"personId":who.id})).await?;
    send(owner, "people.remove", json!({"personId":who.id})).await?;
    Ok(())
}
#[gpui_kit::test]
fn native_sharing(cx: &mut TestAppContext) {
    let result = exercise(cx);
    assert!(result.is_ok(), "{result:?}");
}
fn exercise(cx: &mut TestAppContext) -> Result<()> {
    assert!(matches_person(
        Some("Björk"),
        Some("friend@example.com"),
        "bjork friend"
    ));
    let (shell, window, _events) = super::super::tests::demo_window(cx, false)?;
    cx.update_window(window, |_, w, cx| -> Result<()> {
        shell.update(cx, |v, cx| {
            v.library.demo = None;
            v.share_current(w, cx);
            let info = ShareSettings {
                container_id: v.nav.current.id.clone(),
                inherited: vec![],
                invitations: vec![],
                link: None,
                owner_display_name: None,
            };
            v.sharing.data = Some(Data::Owner(info, None));
        });
        w.render_frame(cx);
        assert!(w.find_all("share-invite").is_empty());
        assert_eq!(w.find_all("share-name").len(), 1);
        shell.update(cx, |v, cx| {
            if let Some(Data::Owner(settings, _)) = &mut v.sharing.data {
                settings.owner_display_name = Some("Member".into());
            }
            cx.notify();
        });
        w.render_frame(cx);
        let entry = w.find_all("share-entry")[0].bounds();
        assert_eq!(entry.size.height, px(32.));
        assert_eq!(
            entry.size.height,
            w.find_all("share-invite")[0].bounds().size.height
        );
        w.click("share-entry", cx);
        w.input("Françoise", cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        w.input("Björk", cx);
        w.render_frame(cx);
        assert_eq!(shell.read(cx).sharing.value(cx), "Björk");
        w.click("Can edit", cx);
        assert!(shell.read(cx).sharing.can_edit);
        w.render_frame(cx);
        w.click("Can view", cx);
        assert!(!shell.read(cx).sharing.can_edit);
        shell.update(cx, |v, cx| {
            v.close(w, cx);
            v.go("shared", w, cx);
        });
        Ok(())
    })??;
    cx.run_until_parked();
    let rows = serde_json::from_value(
        json!({"entries":[{"containerId":"gone","role":null,"available":false,"name":null,"kind":null,"owner":{"displayName":"Owner","avatarHue":30,"id":"person"},"containers":[],"via":{"link":true,"invitation":false}}]}),
    )?;
    cx.update_window(window, |_, w, cx| -> Result<()> {
        shell.update(cx, |v, cx| {
            v.sharing.data = Some(Data::Shared(rows));
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find_all("remove-reference-gone").len(), 1);
        assert!(w.find_all("open-gone").is_empty());
        let preview=serde_json::from_value(json!({"albums":2, "fields":0, "folders":1,"lists":1,"reused":0,"skippedFields":["Private field"],"problems":[]}))?;
        shell.update(cx,|v,cx|{
            v.sharing.name=input("My copy".into(),w,cx);
            v.sharing_dialog(Place::Copy("sample".into(),"root".into()),w,cx);
            v.sharing.data=Some(Data::Preview(preview));
        });
        w.render_frame(cx);
        assert_eq!(w.find_all("make-copy").len(),1);
        shell.update(cx,|v,cx|{
            let mut next=v.library.clone();
            next.inbox=Some(std::sync::Arc::default());
            v.receive(next,cx);
        });
        assert!(shell.read(cx).sharing.data.is_none());
        Ok(())
    })??;
    Ok(())
}

#[gpui_kit::test]
fn desktop_share_from_another_row(cx: &mut TestAppContext) {
    let result = target_row(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn target_row(cx: &mut TestAppContext) -> Result<()> {
    let (shell, window, _events) = super::super::tests::demo_window_at(cx, false, 960., 540.)?;
    cx.update_window(window, |_, w, cx| -> Result<()> {
        shell.update(cx, |v, cx| {
            v.library.demo = None;
            cx.notify();
        });
        w.render_frame(cx);
        let view = shell.read(cx);
        let home = view.nav.current.id.clone();
        let other = view
            .catalog
            .items
            .values()
            .find(|i| i.name == "Jazz")
            .context("Jazz")?
            .id
            .clone();
        let row = format!("location-{other}");
        w.right_click(row.clone(), cx);
        w.render_frame(cx);
        let menu = w.find_all("tree-actions")[0].bounds();
        assert!(menu.bottom() <= w.find_all(row.clone())[0].bounds().top());
        w.click("row-Share…", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).sharing.place == Some(Place::Owner(other.clone())));
        assert_eq!(shell.read(cx).nav.current.id, home);
        w.press("escape", cx);
        w.render_frame(cx);
        w.right_click(row, cx);
        w.render_frame(cx);
        w.press("shift-s", cx);
        w.render_frame(cx);
        assert!(shell.read(cx).sharing.place == Some(Place::Owner(other)));
        Ok(())
    })?
}
