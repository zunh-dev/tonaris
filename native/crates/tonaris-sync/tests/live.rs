//! Run via bun run test:desktop-sync. Each run gets a new Postgres schema and two grants.
use anyhow::{Context, Result, anyhow, ensure};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::timeout;
use tonaris_core::{
    ids::Ids,
    wire::{Container, KnownOutcome, Mutation, MutationResult, Outcome},
};
use tonaris_sync::{Access, Client, CollectionSnapshot, Paths, Session, Stage, Status, Store};

#[derive(Deserialize)]
struct Identity {
    id: String,
    email: String,
    token: String,
}
#[derive(Deserialize)]
struct Server {
    url: String,
    clients: [Identity; 2],
}

fn id() -> Result<String> {
    Ok(Ids::default()
        .generate()
        .map_err(anyhow::Error::msg)?
        .to_string())
}
fn create(key: &str, parent: Option<&str>, name: &str) -> Result<Mutation> {
    Ok(serde_json::from_value(
        json!({"name":"container.create","mutationId":id()?,"args":{"id":key,"name":name,"kind":if parent.is_some(){"list"}else{"folder"},"parentId":parent}}),
    )?)
}
fn rename(key: &str, old: &str, new: &str) -> Result<Mutation> {
    Ok(serde_json::from_value(
        json!({"name":"container.rename","mutationId":id()?,"args":{"id":key,"name":new},"base":{"name":old}}),
    )?)
}
async fn wait(
    session: &Session,
    label: &str,
    test: impl Fn(&CollectionSnapshot) -> bool + Send + Sync,
) -> Result<()> {
    let mut updates = session.subscribe();
    timeout(Duration::from_secs(8), updates.wait_for(|s| test(s)))
        .await
        .with_context(|| {
            let last = session.snapshot();
            format!(
                "waiting for {label}, {:?} {:?} seq {:?}",
                last.access, last.status, last.seq
            )
        })??;
    Ok(())
}
async fn submit(client: &Client, message: &Value) -> Result<u64> {
    let reply: MutationResult = client
        .request(Method::POST, "/v1/mutations")?
        .json(message)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if let Outcome::Known(KnownOutcome::Confirmed(saved)) = reply.outcome {
        return Ok(saved.seq);
    }
    Err(anyhow!("{} refused: {:?}", message["name"], reply.outcome))
}

async fn share(owner: &Client, guest: Client, paths: Paths, email: &str, root: &str) -> Result<()> {
    for (client, name) in [(owner, "Owner"), (&guest, "Guest")] {
        submit(client,&json!({"mutationId":id()?,"name":"account.setDisplayName","args":{"displayName":name}})).await?;
    }
    let grant = id()?;
    submit(owner,&json!({"mutationId":id()?,"name":"share.invite","args":{"grantId":grant,"containerId":root,"email":email,"role":"edit"}})).await?;
    submit(
        &guest,
        &json!({"mutationId":id()?,"name":"share.accept","args":{"grantId":grant}}),
    )
    .await?;
    let session = Session::start(guest, Store::open(paths, Some(root))?)?;
    wait(&session, "editor snapshot", |s| {
        s.access == Access::Edit && s.status == Status::Live
    })
    .await?;
    let edit = rename(root, "Reconnected", "Shared edit")?;
    session.local(move |store| store.enqueue(&[edit])).await?;
    wait(&session, "owner write count", |s| {
        s.saves()
            .is_ok_and(|saves| saves.iter().any(|r| r.stage == Stage::Confirmed))
    })
    .await?;
    assert_eq!(
        session
            .snapshot()
            .record::<Container>("container", root)?
            .context("missing list")?
            .name,
        "Shared edit"
    );
    submit(
        owner,
        &json!({"mutationId":id()?,"name":"share.setRole","args":{"grantId":grant,"role":"view"}}),
    )
    .await?;
    wait(&session, "downgrade", |s| s.access == Access::View).await?;
    let blocked = rename(root, "Shared edit", "Forbidden")?;
    assert!(session.local(move |s| s.enqueue(&[blocked])).await.is_err());
    submit(
        owner,
        &json!({"mutationId":id()?,"name":"share.revoke","args":{"grantId":grant}}),
    )
    .await?;
    wait(&session, "revocation", |s| s.access == Access::Lost).await?;
    assert!(session.snapshot().all("container").is_err());
    session.stop().await;
    Ok(())
}

async fn skipped(session: &Session) -> Result<()> {
    let id_of_duplicate = id()?;
    let duplicate = create(&id_of_duplicate, None, "Collection")?;
    let child = create(&id()?, Some(&id_of_duplicate), "Skipped")?;
    let independent = create(&id()?, None, "Elsewhere")?;
    session
        .local(move |store| store.enqueue(&[duplicate, child, independent]))
        .await?;
    wait(session, "skipped dependency", |s| {
        s.reports().is_ok_and(|reports| {
            reports.iter().any(|report| {
                report.items.len() == 3
                    && report.items[1].stage == Stage::Skipped
                    && report.items[2].stage == Stage::Confirmed
            })
        })
    })
    .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "run bun run test:desktop-sync to start the disposable API"]
async fn desktop_conformance() -> Result<()> {
    let Server {
        url,
        clients: [owner, editor],
    } = serde_json::from_str(&std::env::var("TONARIS_TEST_API")?)?;
    let dir = tempfile::tempdir()?;
    let paths = |id: &str| Paths::at(dir.path(), &dir.path().join("cache"), &url, id);
    let account = paths(&owner.id)?;
    let client = Client::new(&url, owner.token)?;
    let session = Session::start(client.clone(), Store::open(account.clone(), None)?)?;
    wait(&session, "initial bootstrap and live", |s| {
        s.status == Status::Live
    })
    .await?;
    let (parent, root) = (id()?, id()?);
    let folder = create(&parent, None, "Collection")?;
    let list = create(&root, Some(&parent), "First")?;
    let replay = serde_json::to_value(&list)?;
    session
        .local(move |store| store.enqueue(&[folder, list]))
        .await?;
    wait(&session, "batch", |s| {
        s.saves().is_ok_and(|items| {
            items.len() == 2 && items.iter().all(|i| i.stage == Stage::Confirmed)
        })
    })
    .await?;
    assert!(session.snapshot().reports()?.is_empty());
    let saved = session.snapshot().seq.context("missing cursor")?;
    assert_eq!(submit(&client, &replay).await?, saved);
    assert_eq!(session.snapshot().count("container", &parent)?, 1);
    skipped(&session).await?;
    session.stop().await;
    let other = serde_json::to_value(rename(&root, "First", "Reconnected")?)?;
    let position = submit(&client, &other).await?;
    let session = Session::start(client.clone(), Store::open(account.clone(), None)?)?;
    wait(&session, "cursor replay", |s| {
        s.status == Status::Live && s.seq == Some(position)
    })
    .await?;
    timeout(Duration::from_secs(1), session.await_seq(position)).await??;
    assert!(session.snapshot().elsewhere.contains(&root));
    let stale = rename(&root, "First", "CAS")?;
    session.local(move |store| store.enqueue(&[stale])).await?;
    wait(&session, "conflicting rename", |s| {
        s.saves()
            .is_ok_and(|saves| saves.iter().any(|save| save.stage == Stage::Conflict))
    })
    .await?;
    assert_eq!(
        session
            .snapshot()
            .record::<Container>("container", &root)?
            .context("missing root")?
            .name,
        "Reconnected"
    );
    session.stop().await;
    let mut store = Store::open(account.clone(), None)?;
    let mut wrong: Value = client
        .request(Method::GET, "/v1/sync/bootstrap")?
        .send()
        .await?
        .json()
        .await?;
    wrong["seq"] = json!(position + 1000);
    store.bootstrap(wrong.to_string().as_bytes())?;
    let session = Session::start(client.clone(), store)?;
    wait(&session, "reset and fresh bootstrap", |s| {
        s.status == Status::Live && s.seq == Some(position)
    })
    .await?;
    share(
        &client,
        Client::new(&url, editor.token)?,
        paths(&editor.id)?,
        &editor.email,
        &root,
    )
    .await?;
    session.sign_out().await?;
    ensure!(!account.database(None).exists(), "sign-out left a database");
    let mut store = Store::open(account.clone(), None)?;
    store.bootstrap(wrong.to_string().as_bytes())?;
    let old = store.snapshot();
    let refused = Session::start(Client::new(&url, "invalid".into())?, store)?;
    wait(&refused, "401", |s| s.status == Status::SignedOut).await?;
    refused.stop().await;
    assert!(!account.database(None).exists());
    assert!(old.all("album").is_err());
    Ok(())
}
