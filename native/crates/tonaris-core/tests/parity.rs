use serde::Deserialize;
use serde_json::{Value, json};
use tonaris_core::{
    normalize::{case_fold, latin_key, matches, name_key, search_key},
    order,
    search::{Index, Page},
    wire::{Album, Container, Membership, SortDir, SortMode},
};
type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn normalization() -> Test {
    let v: Value = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/normalize.json"
    ))?;
    let array = |key: &str| v[key].as_array().ok_or("no cases");
    for (field, key) in [
        ("nameKey", name_key as fn(&str) -> String),
        ("searchKey", search_key),
        ("latinKey", latin_key),
    ] {
        for case in array(field)? {
            assert_eq!(
                key(case["input"].as_str().ok_or("input")?),
                case["key"],
                "{case}"
            );
        }
    }
    for (field, same) in [("sameName", true), ("differentName", false)] {
        for pair in array(field)? {
            assert_eq!(
                name_key(pair[0].as_str().ok_or("first")?)
                    == name_key(pair[1].as_str().ok_or("second")?),
                same
            );
        }
    }
    for row in array("renames")? {
        let after = name_key(row["to"].as_str().ok_or("name")?);
        let conflict = row["siblings"]
            .as_array()
            .ok_or("siblings")?
            .iter()
            .find(|r| {
                r["id"] != row["rename"] && r["name"].as_str().is_some_and(|s| name_key(s) == after)
            });
        assert_eq!(
            conflict.map(|r| &r["id"]),
            row["conflictsWith"].as_str().map(|_| &row["conflictsWith"])
        );
    }
    for row in array("search")? {
        assert_eq!(
            matches(
                row["query"].as_str().ok_or("query")?,
                row["text"].as_str().ok_or("text")?
            ),
            row["matches"],
            "{row}"
        );
    }
    Ok(())
}

#[test]
fn unicode_default_full_folding() -> Test {
    let mut count = 0;
    for line in include_str!("../../../../packages/domain/fixtures/CaseFolding-18.0.0.txt").lines()
    {
        let parts: Vec<_> = line.split(';').map(str::trim).collect();
        if let [point, "F" | "C", output, ..] = parts.as_slice() {
            let scalar = |code: &str| u32::from_str_radix(code, 16).ok().and_then(char::from_u32);
            let input = scalar(point).ok_or("not a scalar")?;
            let expected: String = output.split_whitespace().filter_map(scalar).collect();
            assert_eq!(case_fold(&input.to_string()), expected, "{point}");
            count += 1;
        }
    }
    assert!(count > 1500);
    Ok(())
}

#[derive(Deserialize)]
struct SearchCases {
    containers: Vec<Value>,
    albums: Vec<Value>,
    queries: Vec<Value>,
}
fn active(row: &Value) -> bool {
    row["trashed"] != true
}

// The fixtures only carry the columns that affect ordering or search.
fn container(row: &Value) -> serde_json::Result<Container> {
    serde_json::from_value(json!({
        "id":row.get("id").unwrap_or_else(|| &row["ref"]), "kind":row["kind"],
        "name":row["name"], "parentId":row["parent"],
        "description":null,"color":null,"icon":null
    }))
}
fn album(row: &Value) -> serde_json::Result<Album> {
    serde_json::from_value(json!({
        "id":row.get("id").unwrap_or_else(|| &row["ref"]), "title":row["title"],
        "artistCredit":row.get("artistCredit").unwrap_or_else(|| &row["artist"]),
        "originalYear":row["originalYear"], "recordingYearStart":row["recordingYearStart"],
        "recordingYearEnd":row["recordingYearEnd"], "releaseType":row["releaseType"],
        "isLive":row["isLive"],"artworkUrl":null
    }))
}

#[test]
fn search() -> Test {
    let cases: SearchCases = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/search.json"
    ))?;
    let containers = cases
        .containers
        .iter()
        .filter(|row| active(row))
        .map(container)
        .collect::<Result<Vec<_>, _>>()?;
    let albums = cases
        .albums
        .iter()
        .filter(|row| active(row))
        .map(album)
        .collect::<Result<Vec<_>, _>>()?;
    let mut memberships = vec![];
    for album in cases.albums.iter().filter(|row| active(row)) {
        for list in album["lists"].as_array().ok_or("lists")? {
            memberships.push(Membership {
                extra: std::collections::BTreeMap::new(),
                album_id: album["ref"].as_str().ok_or("id")?.into(),
                list_id: list.as_str().ok_or("list")?.into(),
                added_at: String::new(),
            });
        }
    }
    let index = Index::new(&containers, &albums, &memberships);
    for q in &cases.queries {
        let hits = index.find(
            q["query"].as_str().ok_or("query")?,
            usize::try_from(q["limit"].as_u64().unwrap_or(8))?,
        );
        let result = |page: Page<'_>, records: bool| {
            let items: Vec<_> = page
                .ids
                .iter()
                .map(|&id| {
                    if records {
                        let title = albums.iter().find(|a| a.id == id).map(|a| &a.title);
                        json!({"title":title,"lists":index.lists(id)})
                    } else {
                        let mut path = index.path(id);
                        let name = path.pop();
                        json!({"name":name,"location":path})
                    }
                })
                .collect();
            json!({"items":items,"total":page.total})
        };
        assert_eq!(result(hits.folders, false), q["folders"], "{q}");
        assert_eq!(result(hits.lists, false), q["lists"], "{q}");
        assert_eq!(result(hits.albums, true), q["albums"], "{q}");
    }
    Ok(())
}

#[test]
fn location_uses_folded_path_then_list_id() -> Test {
    let containers = json!([
        {"id":"a","name":"Älbums","kind":"list"},
        {"id":"b","name":"Albums","kind":"list"},
        {"id":"c","name":"Jazz","kind":"list"}
    ])
    .as_array()
    .ok_or("lists")?
    .iter()
    .map(container)
    .collect::<Result<Vec<_>, _>>()?;
    let memberships = ["c", "b", "a"].map(|list_id| Membership {
        extra: std::collections::BTreeMap::new(),
        list_id: list_id.into(),
        album_id: "r".into(),
        added_at: String::new(),
    });
    let index = Index::new(&containers, &[], &memberships);
    assert_eq!(index.lists("r"), [["Älbums"], ["Albums"], ["Jazz"]]);
    Ok(())
}

#[test]
fn sorting_and_grouping() -> Test {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/order.json"
    ))?;
    let albums: Vec<Album> = data["albums"]
        .as_array()
        .ok_or("albums")?
        .iter()
        .map(album)
        .collect::<Result<_, _>>()?;
    let containers: Vec<Container> = data["containers"]
        .as_array()
        .ok_or("containers")?
        .iter()
        .map(container)
        .collect::<Result<_, _>>()?;
    let album_keys = serde_json::from_value(data["albumKeys"].clone())?;
    let container_keys = serde_json::from_value(data["containerKeys"].clone())?;
    let ids = |rows: &[&Album]| rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>();
    let mut inbox = albums.iter().collect::<Vec<_>>();
    order::unsorted(&mut inbox);
    assert_eq!(json!(ids(&inbox)), data["unsorted"]);
    for dir in SortDir::ALL {
        for mode in SortMode::ALL {
            let expected = &data["albumSorts"][mode.as_str()][dir.as_str()];
            if !expected.is_null() {
                let mut rows = albums.iter().collect::<Vec<_>>();
                order::albums(&mut rows, mode, dir, &album_keys);
                assert_eq!(json!(ids(&rows)), expected["combined"]);
                let sections: Vec<_> = order::sections(&rows)
                    .into_iter()
                    .map(|(name, group)| json!({"group":name,"ids":ids(&group)}))
                    .collect();
                assert_eq!(json!(sections), expected["sections"]);
            }
            let expected = &data["containerSorts"][mode.as_str()][dir.as_str()];
            if !expected.is_null() {
                let mut rows = containers.iter().collect::<Vec<_>>();
                order::containers(&mut rows, mode, dir, &container_keys);
                assert_eq!(
                    json!(rows.iter().map(|c| &c.id).collect::<Vec<_>>()),
                    *expected
                );
            }
        }
    }
    Ok(())
}
