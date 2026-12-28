use serde_json::{Value, json};
use tonaris_core::wire::{
    Batch, Bootstrap, Change, Command, Container, ContainerIcon, Entity, ErrorCode, KnownOutcome,
    Mutation, MutationResult, Outcome, Problem,
};

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn sync_trace() -> Test {
    let trace: Value = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/sync.json"
    ))?;
    for snapshot in trace["snapshots"].as_array().ok_or("no snapshots")? {
        let decoded: Bootstrap = serde_json::from_value(snapshot.clone())?;
        assert_eq!(serde_json::to_value(decoded)?, *snapshot);
    }
    for stream in trace["streams"].as_array().ok_or("no streams")? {
        for event in stream["changes"].as_array().ok_or("no changes")? {
            let change: Change = serde_json::from_value(event.clone())?;
            assert_eq!(
                matches!(change.entity, Entity::Known(_)),
                event["entity"] == "album"
            );
            assert_eq!(serde_json::to_value(change)?, *event);
        }
    }
    for write in trace["writes"].as_array().ok_or("no writes")? {
        let mutation: Mutation = serde_json::from_value(write["mutation"].clone())?;
        assert_eq!(serde_json::to_value(mutation)?, write["mutation"]);
        for response in write["responses"].as_array().ok_or("no responses")? {
            if let Some(body) = response.get("body") {
                if response["status"] != 200 {
                    let error: Problem = serde_json::from_value(body.clone())?;
                    assert_eq!(error.local_code(), &ErrorCode::InternalError);
                    assert_eq!(serde_json::to_value(error)?, *body);
                    continue;
                }
                let result: MutationResult = serde_json::from_value(body.clone())?;
                assert!(matches!(result.outcome, Outcome::Known(_)));
                assert_eq!(serde_json::to_value(result)?, *body);
            }
        }
    }
    Ok(())
}

#[test]
fn patch_null_and_batch_dependency_survive() -> Test {
    assert_eq!(Command::NAMES.len(), 53);
    let value = json!({"batchId":"b","items":[
        {"mutationId":"a","name":"album.update","args":{"id":"a","originalYear":null},"base":{"originalYear":1970}},
        {"mutationId":"c","name":"album.describe","args":{"id":"a","description":"hi"},"base":{"description":null},"dependsOn":["a"]}
    ]});
    let batch: Batch = serde_json::from_value(value.clone())?;
    assert_eq!(serde_json::to_value(batch)?, value);
    Ok(())
}

#[test]
fn incomplete_known_rows_are_not_deletions() -> Test {
    let mut event = json!({"seq":7,"entity":"album","id":"a","op":"update","mutationId":null});
    assert!(serde_json::from_value::<Change>(event.clone()).is_err());
    event["data"] = json!({"id":"a","title":"A","artistCredit":"B","originalYear":1990});
    assert!(serde_json::from_value::<Change>(event.clone()).is_err());
    event["data"] = json!({"id":"a","title":"A","artistCredit":"B","originalYear":1990,
      "releaseType":null,"recordingYearStart":null,"recordingYearEnd":null,"isLive":null,"artworkUrl":null,"futureFlag":true});
    let change: Change = serde_json::from_value(event.clone())?;
    assert_eq!(serde_json::to_value(change)?, event);
    Ok(())
}

#[test]
fn conflict_base_and_failure_details_survive() -> Test {
    for base in [None, Some(Value::Null)] {
        let mut item = json!({"field":"description","current":"Seattle","attempted":"Aberdeen"});
        if let Some(value) = base {
            item["base"] = value;
        }
        let conflict = json!({"status":"conflict","conflicts":[item]});
        let outcome: KnownOutcome = serde_json::from_value(conflict.clone())?;
        assert_eq!(serde_json::to_value(outcome)?, conflict);
    }
    let unknown = json!({"status":"failed","code":"new_code","problem":{"status":409,"code":"new_code","type":"about:blank","title":"Conflict","detail":"Example"}});
    let outcome: Outcome = serde_json::from_value(unknown.clone())?;
    let Outcome::Known(KnownOutcome::Failed(ref failure)) = outcome else {
        return Err("missing failure".into());
    };
    assert_eq!(failure.local_code(), &ErrorCode::InternalError);
    assert_eq!(failure.problem.local_code(), &ErrorCode::InternalError);
    assert_eq!(serde_json::to_value(outcome)?, unknown);
    Ok(())
}

#[test]
fn additions_keep_their_payload() -> Test {
    let message = json!({"seq":7,"entity":"concert","id":"a","op":"revised","mutationId":null,"data":{"new":true}});
    let decoded: Change = serde_json::from_value(message.clone())?;
    assert!(matches!(decoded.entity, Entity::Unknown { .. }));
    assert_eq!(serde_json::to_value(decoded)?, message);
    let broken = json!({"seq":7,"entity":"album","id":"a","op":"insert","mutationId":null,"data":{"new":true}});
    assert!(serde_json::from_value::<Change>(broken).is_err());
    let new = json!({"type":"about:blank","status":425,"title":"Retry","detail":"Try again later","code":"new_code"});
    let problem: Problem = serde_json::from_value(new.clone())?;
    assert_eq!(problem.local_code(), &ErrorCode::InternalError);
    assert_eq!(serde_json::to_value(problem)?, new);
    let list: Container = serde_json::from_value(
        json!({"id":"a","name":"Jazz","parentId":null,"color":null,"description":null,"kind":"list","icon":"unknown-icon"}),
    )?;
    assert!(matches!(list.icon, Some(ContainerIcon::Unknown(_))));
    assert_eq!(ContainerIcon::ALL.len(), 120);
    Ok(())
}
