use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::sync::Arc;
use tonaris_core::wire::{Change, Mutation};
use tonaris_sync::{Access, Device, Lane, Paths, Request, Resubmitted, Stage, Store};

const TRACE: &str = include_str!("../../../../packages/domain/fixtures/sync.json");
fn setup() -> Result<(tempfile::TempDir, Paths, Store, Value)> {
    let dir = tempfile::tempdir()?;
    let paths = Paths::at(
        dir.path(),
        &dir.path().join("cache"),
        "https://a.test",
        "person",
    )?;
    let mut store = Store::open(paths.clone(), None)?;
    let trace: Value = serde_json::from_str(TRACE)?;
    store.bootstrap(trace["snapshots"][0].to_string().as_bytes())?;
    Ok((dir, paths, store, trace))
}
#[test]
fn copy_is_atomic_across_gaps_and_restart() -> Result<()> {
    let (dir, paths, mut store, trace) = setup()?;
    let lock = paths.lock_desktop()?;
    assert!(paths.lock_desktop().is_err());
    drop(lock);
    assert!(paths.lock_desktop().is_ok());
    let initial = store.snapshot();
    assert!(initial.last_sync.is_some());
    let mut updates = store.subscribe();
    let changes: Vec<Change> = serde_json::from_value(trace["streams"][0]["changes"].clone())?;
    let mut invalid = changes.clone();
    invalid[1].seq += 1;
    assert!(store.apply(&invalid).is_err());
    assert!(store.bootstrap(&b"{\"albums\": ["[..]).is_err());
    assert!(!updates.has_changed()?);
    store.apply(&changes)?;
    assert_eq!(updates.borrow_and_update().seq, Some(7));
    assert_eq!(initial.all("album")?[0]["title"], "Lights");
    assert_eq!(store.snapshot().all("album")?[0]["title"], "Shore");
    assert!(store.snapshot().elsewhere.contains(&changes[0].id));
    let device = Device {
        last_view: Some("unsorted".into()),
        show_lists: Some(true),
        window: Some([10, 20, 1200, 820]),
        expanded: vec!["folder".into()],
        sidebar_width: Some(230),
        panel_hidden: true,
        ..Device::default()
    };
    store.remember(&device)?;
    drop(store);
    let reopened = Store::open(paths.clone(), None)?;
    assert_eq!(reopened.snapshot().device, device);
    let legacy: Device = serde_json::from_str(r#"{"sidebarHidden":true}"#)?;
    assert!(legacy.sidebar_hidden && !legacy.panel_hidden);
    assert_eq!(reopened.snapshot().seq, Some(7));
    for (api, person) in [
        ("https://a.test", "different"),
        ("https://b.test", "person"),
    ] {
        let other = Paths::at(dir.path(), dir.path(), api, person)?;
        assert_eq!(Store::open(other, None)?.snapshot().seq, None);
    }
    drop((updates, reopened, initial));
    paths.clear()?;
    assert!(!paths.database(None).exists());
    Ok(())
}

#[test]
fn awaiting_position_and_late_conflict() -> Result<()> {
    let (_dir, paths, mut store, trace) = setup()?;
    let request: Mutation = serde_json::from_value(trace["writes"][0]["mutation"].clone())?;
    let id = request.mutation_id.clone();
    store.enqueue(std::slice::from_ref(&request))?;
    assert_eq!(store.snapshot().all("album")?[0]["title"], "Another title");
    assert_eq!(store.snapshot().search("album", "another", 8)?.0, 1);
    let original = serde_json::to_value(store.next(Lane::Main)?)?;
    drop(store);
    let mut resumed = Store::open(paths.clone(), None)?;
    assert_eq!(resumed.snapshot().saves()?[0].stage, Stage::Unconfirmed);
    assert_eq!(serde_json::to_value(resumed.next(Lane::Main)?)?, original);
    resumed.answered(&[serde_json::from_value(
        trace["writes"][0]["responses"][1]["body"].clone(),
    )?])?;
    assert_eq!(resumed.snapshot().all("album")?[0]["title"], "Lights");
    resumed.apply(&serde_json::from_value::<Vec<_>>(
        trace["streams"][0]["changes"].clone(),
    )?)?;
    drop(resumed);
    let mut retry = Store::open(paths.clone(), None)?;
    assert_eq!(retry.snapshot().saves()?[0].stage, Stage::Conflict);
    let submitted = retry.resubmit(&[id])?;
    let Resubmitted::Sent(fresh) = &submitted[0] else {
        return Err(anyhow::anyhow!("no retry"));
    };
    assert_ne!(*fresh, request.mutation_id);
    let job = serde_json::to_value(retry.next(Lane::Main)?)?;
    assert_eq!(job["base"]["title"], "Shore");
    retry.answered(&[serde_json::from_value(
        json!({"mutationId":fresh,"outcome":{"status":"confirmed","seq":8,"result":{}}}),
    )?])?;
    assert_eq!(retry.snapshot().saves()?[0].stage, Stage::Waiting);
    assert!(!paths.outstanding()?);
    assert!(retry.next(Lane::Main)?.is_none());
    let mut event = trace["streams"][2]["changes"][0].clone();
    event["mutationId"] = json!(fresh);
    event["data"]["title"] = job["args"]["title"].clone();
    retry.apply(&[serde_json::from_value(event)?])?;
    assert_eq!(retry.snapshot().saves()?[0].stage, Stage::Confirmed);
    assert!(retry.snapshot().elsewhere.is_empty());
    assert_eq!(retry.snapshot().search("album", "another", 8)?.0, 1);
    Ok(())
}

#[test]
fn two_lanes_and_batch_boundaries() -> Result<()> {
    let (_dir, paths, mut store, _) = setup()?;
    let mut jobs = Vec::new();
    for i in 0..201 {
        let parent = if i == 0 { Value::Null } else { json!("id0") };
        jobs.push(serde_json::from_value(json!({"name":"container.create","mutationId":i.to_string(),
            "args":{"kind":"folder","name":format!("Folder {i}"),"id":format!("id{i}"),"parentId":parent}}))?);
    }
    store.enqueue(&jobs)?;
    let capture = |id: &str| {
        serde_json::from_value::<Mutation>(
            json!({"name":"album.capture","mutationId":id,"args":{"albumId":id,"listId":"list","link":"https://tidal.com/album/1"}}),
        )
    };
    store.enqueue(&[capture("a")?, capture("b")?])?;
    assert!(store.next(Lane::Capture)?.is_none());
    let Some(Request::Many(batch)) = store.next(Lane::Main)? else {
        return Err(anyhow::anyhow!("no batch"));
    };
    assert_eq!(batch.items.len(), 200);
    assert_eq!(batch.items[1].depends_on, ["0"]);
    let mut answers = Vec::new();
    for i in 0..200 {
        let outcome = if i == 0 {
            json!({"status":"conflict","conflicts":[]})
        } else {
            json!({"status":"skipped","dependsOn":"0","because":"conflict"})
        };
        answers.push(serde_json::from_value(
            json!({"mutationId":i.to_string(),"outcome":outcome}),
        )?);
    }
    store.answered(&answers)?;
    assert!(store.next(Lane::Main)?.is_none());
    assert_eq!(store.snapshot().saves()?[200].stage, Stage::Skipped);
    let first = store.next(Lane::Capture)?.context("no capture")?;
    assert_eq!(serde_json::to_value(&first)?["mutationId"], "a");
    store.unconfirmed(&first)?;
    drop(store);
    let mut reopened = Store::open(paths, None)?;
    assert_eq!(reopened.snapshot().reports()?[0].items.len(), 201);
    assert_eq!(
        serde_json::to_value(reopened.next(Lane::Capture)?)?,
        serde_json::to_value(first)?
    );
    Ok(())
}

#[test]
fn incremental_groups_recover_without_overwriting_other_edits() -> Result<()> {
    let (_dir, _paths, mut store, trace) = setup()?;
    let album = &trace["snapshots"][0]["albums"][0]["id"];
    let before = store.snapshot();
    assert_eq!(before.unsorted()?.len(), 1);
    let untouched = before.all("field")?;
    let jobs = serde_json::from_value::<Vec<Mutation>>(json!([
        {"mutationId":"a","name":"membership.add","args":{"albumId":album,"listId":"l"}},
        {"mutationId":"b","name":"order.set","args":{"viewKey":"l","keys":{"a":"a0"}},"base":{"a":null}},
        {"mutationId":"c","name":"album.describe","args":{"id":album,"description":"Still here"},"base":{"description":null}}
    ]))?;
    store.enqueue(&jobs)?;
    let after = store.snapshot();
    assert!(Arc::ptr_eq(&untouched, &after.all("field")?));
    assert_eq!(after.count("membership", "l")?, 1);
    assert_eq!(
        after.memberships(album.as_str().context("album")?)?.len(),
        1
    );
    assert!(after.unsorted()?.is_empty());
    assert_eq!(after.group("position", "l")?[0]["key"], "a0");
    assert_eq!(before.unsorted()?.len(), 1);
    let failed = json!({"status":"failed","code":"denied","problem":{"status":403,"title":"Denied","code":"denied","type":"about:blank"}});
    store.answered(&[serde_json::from_value(
        json!({"mutationId":"a","outcome":failed}),
    )?])?;
    assert_eq!(store.snapshot().unsorted()?.len(), 1);
    assert_eq!(
        store.snapshot().all("album")?[0]["description"],
        "Still here"
    );
    assert_eq!(store.snapshot().saves()?[0].stage, Stage::Failed);
    Ok(())
}

#[test]
fn share_rechecks_and_revokes_old_reads() -> Result<()> {
    let (_dir, paths, owned, trace) = setup()?;
    let mut share = Store::open(paths.clone(), Some("r"))?;
    let mut data = trace["snapshots"][0].clone();
    data["rootId"] = json!("r");
    data["role"] = json!("edit");
    data["owner"] = json!({"avatarHue":null,"displayName":"Owner"});
    share.shared(&serde_json::from_value(data.clone())?)?;
    share.enqueue(&[serde_json::from_value(
        trace["writes"][0]["mutation"].clone(),
    )?])?;
    let old = share.snapshot();
    assert!(owned.snapshot().saves()?.is_empty());
    share.reset(false)?;
    assert!(old.all("album").is_err());
    assert!(share.next(Lane::Main)?.is_none());
    drop(share);
    let mut share = Store::open(paths, Some("r"))?;
    assert_eq!(share.snapshot().access, Access::Checking);
    assert!(share.snapshot().all("album").is_err());
    data["role"] = json!("view");
    share.shared(&serde_json::from_value(data)?)?;
    assert_eq!(share.snapshot().access, Access::View);
    assert_eq!(share.snapshot().all("album")?[0]["title"], "Lights");
    assert!(share.snapshot().saves()?.is_empty());
    let drafts = share.snapshot().interrupted()?;
    assert_eq!(drafts[0].input, json!({"title":"Another title"}));
    share.reset(true)?;
    assert!(share.snapshot().all("album").is_err());
    assert_eq!(share.snapshot().interrupted()?[0].input, drafts[0].input);
    share.dismiss(&drafts[0].id)?;
    assert!(share.snapshot().interrupted()?.is_empty());
    Ok(())
}

#[test]
fn a_retry_uses_only_changed_fields_after_a_reset() -> Result<()> {
    let (_dir, _paths, mut store, trace) = setup()?;
    let mut edit = trace["writes"][0]["mutation"].clone();
    edit["args"]["title"] = json!("Lights");
    edit["args"]["originalYear"] = json!(1999);
    edit["base"]["originalYear"] = json!(2001);
    let id = edit["mutationId"]
        .as_str()
        .context("missing id")?
        .to_owned();
    store.enqueue(&[serde_json::from_value(edit)?])?;
    store.answered(&[serde_json::from_value(
        trace["writes"][0]["responses"][1]["body"].clone(),
    )?])?;
    store.reset(false)?;
    assert!(store.resubmit(std::slice::from_ref(&id)).is_err());
    store.bootstrap(trace["snapshots"][0].to_string().as_bytes())?;
    store.resubmit(&[id])?;
    let job = serde_json::to_value(store.next(Lane::Main)?)?;
    assert_eq!(job["base"], json!({"originalYear":2000}));
    assert_eq!(
        job["args"],
        json!({"id":trace["snapshots"][0]["albums"][0]["id"],"originalYear":1999})
    );
    Ok(())
}

#[test]
fn losing_one_album_removes_its_conflict_details() -> Result<()> {
    let (_dir, paths, _owned, trace) = setup()?;
    let mut share = Store::open(paths.clone(), Some("r"))?;
    let mut data = trace["snapshots"][0].clone();
    data["rootId"] = json!("r");
    data["role"] = json!("edit");
    data["owner"] = json!({"avatarHue":null,"displayName":"Owner"});
    share.shared(&serde_json::from_value(data.clone())?)?;
    share.enqueue(&[serde_json::from_value(
        trace["writes"][0]["mutation"].clone(),
    )?])?;
    share.answered(&[serde_json::from_value(
        trace["writes"][0]["responses"][1]["body"].clone(),
    )?])?;
    let prior = share.snapshot();
    assert_eq!(prior.saves()?[0].stage, Stage::Conflict);
    data["albums"] = json!([]);
    share.shared(&serde_json::from_value(data)?)?;
    assert!(prior.saves().is_err());
    assert!(share.snapshot().saves()?.is_empty());
    drop(share);
    let mut resumed = Store::open(paths, Some("r"))?;
    assert_eq!(
        resumed.snapshot().interrupted()?[0].input,
        json!({"title":"Another title"})
    );
    assert!(resumed.next(Lane::Main)?.is_none());
    Ok(())
}

#[test]
fn optimistic_deletes_update_dependents_and_rollback() -> Result<()> {
    let (_dir, _paths, mut store, trace) = setup()?;
    let mut data = trace["snapshots"][0].clone();
    let id = data["albums"][0]["id"].clone();
    data["containers"] = json!([{"id":"f","parentId":null,"kind":"folder","name":"Folder","color":null,"icon":null,"description":null},{"id":"l","parentId":"f","kind":"list","name":"Music","color":null,"icon":null,"description":null}]);
    data["memberships"] = json!([{"listId":"l","albumId":id,"addedAt":"2026-01-01T00:00:00Z"}]);
    data["positions"] = json!([{"viewKey":"l","itemId":id,"key":"a0"}]);
    data["fieldValues"] = json!([{"albumId":id,"fieldId":"year","value":"2000"}]);
    data["links"] =
        json!([{"albumId":id,"service":"spotify","url":"https://open.spotify.com/album/1"}]);
    store.bootstrap(data.to_string().as_bytes())?;
    for (name, target) in [
        ("album.delete", id),
        ("container.delete", json!("f")),
        ("field.delete", json!("year")),
    ] {
        let args = if name == "field.delete" {
            json!({"id":target,"scopeHash":"initial"})
        } else {
            json!({"id":target,"unitId":"unit"})
        };
        store.enqueue(&[serde_json::from_value(
            json!({"name":name,"mutationId":name,"args":args}),
        )?])?;
        let hidden = store.snapshot();
        if name != "field.delete" {
            assert_eq!(hidden.count("membership", "l")?, 0);
            assert!(hidden.all("position")?.is_empty());
        }
        if name == "container.delete" {
            assert!(hidden.all("container")?.is_empty());
            assert_eq!(hidden.unsorted()?.len(), 1);
        } else {
            assert!(hidden.all("fieldValue")?.is_empty());
        }
        if name == "album.delete" {
            assert!(hidden.all("link")?.is_empty());
        }
        store.answered(&[serde_json::from_value(
            json!({"mutationId":name,"outcome":{"status":"conflict","conflicts":[]}}),
        )?])?;
        assert_eq!(store.snapshot().count("membership", "l")?, 1);
        assert_eq!(store.snapshot().all("position")?.len(), 1);
        assert_eq!(store.snapshot().all("fieldValue")?.len(), 1);
        assert!(store.snapshot().unsorted()?.is_empty());
    }
    Ok(())
}

#[test]
fn offline_placement_forgets_departures_and_leads_unsorted() -> Result<()> {
    let (_dir, _paths, mut store, _) = setup()?;
    let apply =
        |s: &mut Store, m: Value| -> Result<()> { s.enqueue(&[serde_json::from_value(m)?]) };
    apply(
        &mut store,
        json!({"name":"order.set","args":{"viewKey":"unsorted","keys":{"old":"a0"}},"base":{"old":null},"mutationId":"a"}),
    )?;
    apply(
        &mut store,
        json!({"name":"album.create","args":{"id":"new","title":"Test","artistCredit":"One","originalYear":2000,"recordingYearStart":null,"recordingYearEnd":null,"releaseType":null,"isLive":null},"mutationId":"b"}),
    )?;
    let position = |s: &Store| s.snapshot().record::<Value>("position", "unsorted:new");
    assert_eq!(position(&store)?.context("new")?["key"], "Zz");
    let entry = json!({"listId":"list","albumId":"new"});
    apply(
        &mut store,
        json!({"name":"membership.add","args":entry,"mutationId":"c"}),
    )?;
    assert!(position(&store)?.is_none());
    apply(
        &mut store,
        json!({"name":"order.set","args":{"viewKey":"list","keys":{"new":"a0"}},"base":{"new":null},"mutationId":"d"}),
    )?;
    apply(
        &mut store,
        json!({"name":"membership.remove","args":entry,"mutationId":"e"}),
    )?;
    assert!(
        store
            .snapshot()
            .record::<Value>("position", "list:new")?
            .is_none()
    );
    assert_eq!(position(&store)?.context("returned")?["key"], "Zz");
    Ok(())
}

#[test]
fn capture_answer_survives_a_restart_in_its_original_report() -> Result<()> {
    let (_dir, paths, mut store, _) = setup()?;
    let item = |id: &str| {
        serde_json::from_value::<Mutation>(
            json!({"name":"album.capture","mutationId":id,"args":{"albumId":id,"listId":"list","link":"https://tidal.com/album/1"}}),
        )
    };
    store.enqueue(&[item("first")?, item("second")?])?;
    let _ = store.next(Lane::Capture)?;
    store.answered(&[serde_json::from_value(json!({"mutationId":"first","outcome":{"status":"needs_input","need":"match","candidates":[{"releaseGroupId":"r","albumId":null,"title":"Choice"}]}}))?])?;
    let report = store.snapshot().reports()?[0].batch.clone();
    drop(store);
    let mut again = Store::open(paths.clone(), None)?;
    let saved = again.snapshot().saves()?;
    assert_eq!(saved[0].stage, Stage::NeedsInput);
    let mut answer = serde_json::to_value(&saved[0].mutation)?;
    answer["args"]["releaseGroupId"] = json!("r");
    answer["mutationId"] = json!("next");
    let edit = serde_json::from_value(answer)?;
    assert!(again.answer_capture("first", &item("second")?).is_err());
    assert!(again.answer_capture("first", &edit)?);
    assert!(!again.answer_capture("first", &edit)?);
    drop(again);
    let reopened = Store::open(paths, None)?;
    let all = reopened.snapshot().reports()?;
    assert_eq!(all[0].batch, report);
    assert_eq!(all[0].items.len(), 2);
    assert_eq!(all[0].items[0].mutation.mutation_id, "next");
    assert_eq!(all[0].items[1].mutation.mutation_id, "second");
    let mut store = reopened;
    store.answered(&[serde_json::from_value(json!({"mutationId":"next","outcome":{"status":"needs_input","need":"details","candidates":[{"prefill":{"source":"musicbrainz","values":{"title":"Choice"}}}]}}))?])?;
    let mut details = serde_json::to_value(&edit)?;
    details["mutationId"] = json!("final");
    details["args"]["details"] = json!({"title":"Choice","artistCredit":"Someone","originalYear":2006,"recordingYearStart":null,"recordingYearEnd":null,"releaseType":null,"isLive":null});
    assert!(store.answer_capture("next", &serde_json::from_value(details)?)?);
    let resolved = store.snapshot().saves()?;
    assert_eq!(json!(resolved[0].mutation)["args"]["releaseGroupId"], "r");
    store.answered(&[serde_json::from_value(
        json!({"mutationId":"final","outcome":{"status":"confirmed","seq":0,"result":{}}}),
    )?])?;
    assert_eq!(store.snapshot().saves()?[0].stage, Stage::Confirmed);
    Ok(())
}

#[test]
fn retry_addition_preserves_optional_details_and_dependencies() -> Result<()> {
    let (_dir, paths, mut store, _) = setup()?;
    let create = serde_json::from_value(
        json!({"name":"album.create","mutationId":"new","args":{"id":"a","listId":null,"artistCredit":"Manual","title":"Studio","originalYear":1990,"recordingYearStart":null,"recordingYearEnd":null,"releaseType":"album","isLive":false}}),
    )?;
    let link = serde_json::from_value(
        json!({"name":"link.set","mutationId":"link","args":{"albumId":"a","service":"spotify","url":"https://spotify.link/example"},"base":{"url":null}}),
    )?;
    store.enqueue(&[create, link])?;
    assert!(!store.replace_attempt("new", None)?);
    let report = store.snapshot().saves()?[0].batch.clone();
    let _ = store.next(Lane::Main)?;
    store.answered(&[
        serde_json::from_value(json!({"mutationId":"new","outcome":{"status":"failed","code":"capacity_exceeded","problem":{"status":409,"title":"Failed","detail":"Full","code":"capacity_exceeded","type":"about:blank"}}}))?,
        serde_json::from_value(json!({"mutationId":"link","outcome":{"status":"skipped","dependsOn":"new","because":"failed"}}))?
    ])?;
    drop(store);
    let mut again = Store::open(paths, None)?;
    assert!(again.replace_attempt("new", None)?);
    assert!(!again.replace_attempt("new", None)?);
    let saves = again.snapshot().saves()?;
    assert_eq!(saves.len(), 2);
    assert!(
        saves
            .iter()
            .all(|s| s.batch == report && s.stage == Stage::Pending)
    );
    let Some(Request::Many(batch)) = again.next(Lane::Main)? else {
        anyhow::bail!("expected both edits");
    };
    let id = &batch.items[0].mutation.mutation_id;
    assert_ne!(id, "new");
    assert_eq!(batch.items[1].depends_on, [id.as_str()]);
    assert_eq!(
        json!(batch.items[1].mutation)["args"]["url"],
        "https://spotify.link/example"
    );
    Ok(())
}

#[test]
fn desktop_moves_and_duplicate_recovery_require_the_first_step() -> Result<()> {
    let (_dir, paths, mut store, _) = setup()?;
    let item = |name: &str, id: &str, args: Value| {
        serde_json::from_value(json!({"name":name,"mutationId":id,"args":args}))
    };
    let list = |list: &str| json!({"listId":list,"albumId":"album"});
    store.enqueue(&[
        item("membership.add", "add", list("b"))?,
        item("membership.remove", "remove", list("a"))?,
    ])?;
    let Some(Request::Many(batch)) = store.next(Lane::Main)? else {
        anyhow::bail!("missing move")
    };
    assert_eq!(batch.items[1].depends_on, ["add"]);
    store.answered(&[serde_json::from_value(json!({"mutationId":"add","outcome":{"status":"failed","code":"trashed","problem":{"status":409,"title":"Failed","detail":"Gone","code":"trashed","type":"about:blank"}}}))?,
        serde_json::from_value(json!({"mutationId":"remove","outcome":{"status":"skipped","dependsOn":"add","because":"failed"}}))?])?;
    let recovery = json!({"unitId":"album-in-trash"});
    store.enqueue(&[item("trash.recover", "restore", recovery.clone())?])?;
    let _ = store.next(Lane::Main)?;
    store.answered(&[serde_json::from_value(json!({"mutationId":"restore","outcome":{"status":"needs_input","need":"match","candidates":[{"albumId":"duplicate","title":"Choice"}]}}))?])?;
    let pair = [
        item(
            "album.delete",
            "delete",
            json!({"id":"duplicate","unitId":"new"}),
        )?,
        item("trash.recover", "retry", recovery)?,
    ];
    assert!(store.replace_attempt("restore", Some(&pair))?);
    assert!(!store.replace_attempt("restore", Some(&pair))?);
    drop(store);
    let mut again = Store::open(paths, None)?;
    let Some(Request::Many(batch)) = again.next(Lane::Main)? else {
        anyhow::bail!("missing restore")
    };
    assert_eq!(batch.items[1].depends_on, ["delete"]);
    Ok(())
}

#[test]
fn retry_in_report_keeps_the_earlier_base_and_blocked_steps() -> Result<()> {
    use tonaris_sync::Resolution;
    let (_dir, paths, mut store, trace) = setup()?;
    let create = serde_json::from_value(
        json!({"name":"container.create","mutationId":"new","args":{"kind":"folder","id":"one","name":"Folder","parentId":null}}),
    )?;
    let child = serde_json::from_value(
        json!({"name":"container.create","mutationId":"child","args":{"kind":"list","id":"two","name":"List","parentId":"one"}}),
    )?;
    let step = serde_json::from_value(
        json!({"name":"view.set","mutationId":"view","args":{"viewKey":"two","grouped":true},"base":{"grouped":null}}),
    )?;
    let mut previous = trace["writes"][0]["mutation"].clone();
    previous["mutationId"] = json!("edit");
    store.enqueue(&[create, child, step, serde_json::from_value(previous)?])?;
    let batch = store.snapshot().saves()?[0].batch.clone();
    let fail = json!({"status":"failed","code":"denied","problem":{"status":403,"title":"Denied","code":"denied","type":"about:blank"}});
    store.answered(&serde_json::from_value::<Vec<_>>(json!([
        {"mutationId":"new","outcome":fail},
        {"mutationId":"child","outcome":{"status":"skipped","dependsOn":"new","because":"failed"}},
        {"mutationId":"view","outcome":{"status":"skipped","dependsOn":"child","because":"skipped"}},
        {"mutationId":"edit","outcome":fail}
    ]))?)?;
    drop(store);
    let mut store = Store::open(paths, None)?;
    assert!(!store.resolve(Resolution::Retry(vec!["child".into()]))?);
    assert!(store.resolve(Resolution::Retry(vec!["new".into(), "edit".into()]))?);
    let report = store.snapshot().reports()?.remove(0);
    assert_eq!(report.batch, batch);
    assert_eq!(report.items.len(), 4);
    let Some(Request::Many(next)) = store.next(Lane::Main)? else {
        anyhow::bail!("missing batch");
    };
    assert_eq!(next.items.len(), 4);
    for i in [1, 2] {
        assert_eq!(
            next.items[i].depends_on,
            [next.items[i - 1].mutation.mutation_id.as_str()]
        );
    }
    assert_eq!(json!(next.items[3])["base"]["title"], "Old Town");
    Ok(())
}

#[test]
fn apply_mine_requires_the_same_comparison_after_a_new_edit() -> Result<()> {
    use tonaris_sync::{Comparison, Resolution};
    let (_dir, _, mut store, trace) = setup()?;
    store.enqueue(&[serde_json::from_value(
        trace["writes"][0]["mutation"].clone(),
    )?])?;
    store.answered(&[serde_json::from_value(
        trace["writes"][0]["responses"][1]["body"].clone(),
    )?])?;
    let snap = store.snapshot();
    let save = snap.saves()?.remove(0);
    let Comparison::New(preview) = snap.comparison(&save)? else {
        anyhow::bail!("missing comparison");
    };
    assert_eq!(preview["base"]["title"], "Morning");
    let mut duplicate = save.mutation.clone();
    duplicate.mutation_id = "second".into();
    store.enqueue(&[duplicate])?;
    assert_eq!(
        store.snapshot().comparison(&save)?,
        Comparison::New(preview.clone())
    );
    store.answered(&[serde_json::from_value(json!({"mutationId":"second","outcome":{"status":"failed","code":"denied","problem":{"status":403,"title":"Denied","code":"denied","type":"about:blank"}}}))?])?;
    store.dismiss("second")?;
    store.apply(&serde_json::from_value::<Vec<_>>(
        trace["streams"][0]["changes"].clone(),
    )?)?;
    let id = save.mutation.mutation_id;
    assert!(!store.resolve(Resolution::Apply(id.clone(), preview))?);
    assert_eq!(store.snapshot().saves()?[0].stage, Stage::Conflict);
    assert!(store.resolve(Resolution::Dismiss(id))?);
    assert!(store.snapshot().saves()?.is_empty());
    assert_eq!(store.snapshot().all("album")?[0]["title"], "Shore");
    Ok(())
}

#[test]
fn retry_each_required_creation_separately() -> Result<()> {
    use tonaris_sync::Resolution;
    let (_dir, _, mut store, _) = setup()?;
    let a: Mutation = serde_json::from_value(
        json!({"name":"container.create","mutationId":"a","args":{"kind":"list","id":"one","name":"Folder","parentId":null}}),
    )?;
    let b: Mutation = serde_json::from_value(
        json!({"name":"album.create","mutationId":"b","args":{"id":"two","artistCredit":"One","title":"Other","listId":null,"isLive":null,"releaseType":null,"originalYear":null,"recordingYearStart":null,"recordingYearEnd":null}}),
    )?;
    let c: Mutation = serde_json::from_value(
        json!({"name":"membership.add","mutationId":"c","args":{"albumId":"two","listId":"one"}}),
    )?;
    store.enqueue(&[a, b, c])?;
    let fail = json!({"status":"failed","code":"denied","problem":{"status":403,"title":"Denied","code":"denied","type":"about:blank"}});
    store.answered(&serde_json::from_value::<Vec<_>>(json!([
        {"mutationId":"a","outcome":fail},
        {"mutationId":"b","outcome":fail},
        {"mutationId":"c","outcome":{"status":"skipped","dependsOn":"b","because":"failed"}}
    ]))?)?;
    assert!(store.resolve(Resolution::Retry(vec!["a".into()]))?);
    let fresh = store.snapshot().saves()?.remove(0).mutation.mutation_id;
    store.answered(&[serde_json::from_value(
        json!({"mutationId":fresh,"outcome":{"status":"confirmed","seq":0,"result":{}}}),
    )?])?;
    assert!(store.resolve(Resolution::Retry(vec!["b".into()]))?);
    let Some(Request::Many(batch)) = store.next(Lane::Main)? else {
        anyhow::bail!("missing dependent");
    };
    assert_eq!(batch.items.len(), 2);
    assert_eq!(
        batch.items[1].depends_on,
        [batch.items[0].mutation.mutation_id.as_str()]
    );
    Ok(())
}

#[test]
fn unanswered_undo_survives_restart() -> Result<()> {
    let (_dir, paths, store, _) = setup()?;
    let request = json!({"mutationId":"one","selected":[{"seq":2,"target":"Title"}]});
    let other = json!({"mutationId":"other"});
    store.record_undo(&request, false)?;
    drop(store);
    assert!(paths.outstanding()?);
    let reopened = Store::open(paths.clone(), None)?;
    assert_eq!(reopened.snapshot().interrupted()?[0].input, request);
    assert!(reopened.record_undo(&other, false).is_err());
    assert!(reopened.record_undo(&other, true).is_err());
    reopened.record_undo(&request, false)?;
    reopened.record_undo(&request, true)?;
    assert!(!paths.outstanding()?);
    Ok(())
}
