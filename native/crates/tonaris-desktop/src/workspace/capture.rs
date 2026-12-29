//! Build typed envelopes before a paste can reach either queue.
use serde_json::{Value, json};
use std::collections::HashSet;
use tonaris_sync::{
    CollectionSnapshot, Save, Stage,
    core::{
        ids::Ids,
        import::{Imported, Reason, album_list},
        links::{Kind, LinkError, parse_link, same_link},
        tables::MAX_BATCH_ITEMS,
        wire::{Command, Mutation},
    },
};

pub(super) fn id() -> Result<String, String> {
    Ids::default()
        .generate()
        .map(|id| id.to_string())
        .map_err(|_| "Couldn’t create an ID.".to_owned())
}
pub(super) fn command(name: &str, args: Value) -> Result<Mutation, String> {
    let mut envelope = json!({"name":name,"mutationId":id()?});
    envelope["args"] = args;
    serde_json::from_value(envelope).map_err(|_| format!("Couldn’t prepare {name}."))
}
pub(super) fn batch(
    text: &str,
    list: Option<&str>,
    rejected: &mut Vec<(String, String)>,
) -> Result<Vec<Mutation>, String> {
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return Err("Paste an album or track link.".into());
    }
    if lines.len() > MAX_BATCH_ITEMS {
        return Err(format!("Add up to {MAX_BATCH_ITEMS} links at a time."));
    }
    let mut items = Vec::new();
    for (i, link) in lines.into_iter().enumerate() {
        let n = i + 1;
        let failure = match parse_link(link) {
            Ok(parsed) if parsed.kind == Kind::Playlist => Some(format!(
                "Link {n} is a playlist. Use an album or track link to add an album."
            )),
            Ok(_) | Err(LinkError::Short(_)) => None,
            Err(LinkError::Unsupported) => Some(format!(
                "Check link {n}. Paste an album or track from a supported service."
            )),
        };
        if let Some(message) = failure {
            rejected.push((link.to_owned(), message));
        } else {
            items.push(command(
                "album.capture",
                json!({"albumId":id()?,"listId":list,"link":link}),
            )?);
        }
    }
    if items.is_empty() {
        return Err(rejected
            .iter()
            .map(|(_, m)| m.as_str())
            .collect::<Vec<_>>()
            .join("\n"));
    }
    Ok(items)
}
#[cfg(test)]
fn links(text: &str, list: Option<&str>) -> Result<Vec<Mutation>, String> {
    batch(text, list, &mut vec![])
}
pub(super) struct Choice {
    pub item: Imported,
    pub selected: bool,
    pub existing: bool,
}
impl Choice {
    pub fn edit(&self, list: Option<&str>) -> Result<Mutation, String> {
        let row = &self.item;
        command(
            "album.import",
            json!({"albumId":id()?,"listId":list,"link":row.link,"artworkUrl":row.artwork_url,"details":row.details}),
        )
    }
}

pub(super) fn checklist(
    text: &str,
    copy: &CollectionSnapshot,
    list: Option<&str>,
) -> Result<Vec<Choice>, String> {
    let records = album_list(text).map_err(|e| {
        let who = e
            .title
            .filter(|s| !s.is_empty())
            .or_else(|| e.position.map(|p| format!("Album {p}")))
            .unwrap_or_else(|| "Album list".into());
        let message = match e.reason {
            Reason::Count => "Choose a document with 1 to 200 albums.",
            Reason::MissingTitle => "Enter a title.",
            Reason::MissingArtist => "Enter an artist.",
            Reason::MissingYear | Reason::Date => "Check the release year.",
            Reason::Artwork => "Check the HTTPS artwork address.",
            Reason::TooLong => "Shorten the album title or artist credit.",
            Reason::Provider | Reason::Link => "Check the album link and provider.",
            Reason::Duplicate => "Remove the duplicate album link.",
            Reason::Format => "Check the Tonaris album-list JSON.",
        };
        format!("{who}. {message}")
    })?;
    let error = |_| "Couldn’t read this destination.".to_owned();
    let (albums, key) = if let Some(list) = list {
        (copy.group("membership", list).map_err(error)?, "albumId")
    } else {
        (copy.unsorted().map_err(error)?, "id")
    };
    let members = albums
        .iter()
        .filter_map(|m| m[key].as_str())
        .collect::<HashSet<_>>();
    let saved = copy
        .all("link")
        .map_err(error)?
        .iter()
        .filter(|l| l["albumId"].as_str().is_some_and(|id| members.contains(id)))
        .filter_map(|l| parse_link(l["url"].as_str()?).ok())
        .collect::<Vec<_>>();
    Ok(records
        .into_iter()
        .map(|item| {
            let existing = parse_link(&item.link)
                .is_ok_and(|parsed| saved.iter().any(|old| same_link(old, &parsed)));
            Choice {
                item,
                existing,
                selected: true,
            }
        })
        .collect())
}

pub(super) struct ResultRow {
    pub id: String,
    pub report: String,
    pub stage: Stage,
    pub title: String,
    pub args: Value,
    pub outcome: Value,
    pub capture: bool,
}
impl ResultRow {
    pub fn read(save: &Save) -> Option<Self> {
        let (title, args, capture) = match &save.mutation.command {
            Command::AlbumCapture(c) => (c.args.link.clone(), json!(c.args), true),
            Command::AlbumImport(c) => (c.args.details.title.clone(), json!(c.args), false),
            Command::AlbumCreate(c) => (c.args.title.clone(), json!(c.args), false),
            _ => return None,
        };
        Some(Self {
            id: save.mutation.mutation_id.clone(),
            report: save.batch.clone(),
            stage: save.stage,
            title,
            args,
            outcome: json!(save.outcome),
            capture,
        })
    }
    pub const fn pending(&self) -> bool {
        matches!(
            self.stage,
            Stage::Pending | Stage::Unconfirmed | Stage::Waiting
        )
    }
    pub fn status(&self) -> &str {
        let result = &self.outcome["result"];
        match self.stage {
            Stage::Pending => "Waiting to save",
            Stage::Waiting => "Syncing…",
            Stage::Unconfirmed => "Waiting for confirmation",
            Stage::NeedsInput if self.outcome["need"] == "match" => "Choose a match",
            Stage::NeedsInput => "Enter the album details",
            Stage::Failed => {
                let problem = &self.outcome["problem"];
                match self.outcome["code"]
                    .as_str()
                    .or_else(|| problem["code"].as_str())
                {
                    Some("rate_limited" | "capture_rate_limited") => {
                        "Up to 100 captures per hour. Try again later."
                    }
                    Some("capacity_exceeded") => {
                        "Collection full. Up to 50,000 albums including Trash."
                    }
                    _ => problem["detail"]
                        .as_str()
                        .or_else(|| self.outcome["detail"].as_str())
                        .unwrap_or("Couldn’t save this album."),
                }
            }
            Stage::NeedsApproval => "Waiting for approval",
            Stage::Conflict | Stage::Skipped => "Needs review in Activity",
            Stage::Confirmed if result["alreadyInList"] == true => "Already in this list",
            Stage::Confirmed if result["match"] == "restored" => "Restored from Trash",
            Stage::Confirmed if result["match"] == "reused" => "Reused saved album",
            Stage::Confirmed => "Added",
        }
    }
    pub fn answer(&self, choice: Option<Value>) -> Result<Mutation, String> {
        let mut args = self.args.clone();
        if let Some(value) = choice {
            let key = if value.is_string() {
                "releaseGroupId"
            } else {
                "details"
            };
            args[key] = value;
        }
        command("album.capture", args)
    }
}

#[cfg(test)]
pub(super) const DOCUMENT: &str = r#"{"artist":{"name":"artist"},"albums":[{"title":"Imported","release_date":"1978","url":"https://tidal.com/album/17283942"}]}"#;

#[cfg(test)]
async fn wait_for(session: &tonaris_sync::Session, id: &str) -> anyhow::Result<ResultRow> {
    use tokio::time::{Duration, timeout};
    let mut updates = session.subscribe();
    timeout(Duration::from_secs(12), async {
        loop {
            if let Some(row) = updates
                .borrow_and_update()
                .saves()?
                .iter()
                .find(|item| item.mutation.mutation_id == id)
                .and_then(ResultRow::read)
                && !row.pending()
            {
                return Ok(row);
            }
            updates.changed().await?;
        }
    })
    .await?
}

#[cfg(test)]
pub(super) async fn live(
    api: &tonaris_sync::Client,
    origin: &str,
    user: &str,
) -> anyhow::Result<()> {
    use anyhow::Error;
    use tokio::time::{Duration, timeout};
    use tonaris_sync::{Paths, Session, Status, Store};
    let dir = tempfile::tempdir()?;
    let paths = Paths::at(dir.path(), dir.path(), origin, user)?;
    let start = || Session::start(api.clone(), Store::open(paths.clone(), None)?);
    let first = start()?;
    timeout(
        Duration::from_secs(8),
        first.subscribe().wait_for(|s| s.status == Status::Live),
    )
    .await??;
    let batch=links("https://open.spotify.com/album/1KQ1Pf4ikoK1jBbOtOHvOv\nhttps://music.apple.com/us/album/1000000002\nhttps://music.apple.com/us/album/1000000001",None).map_err(Error::msg)?;
    let ids = batch
        .iter()
        .map(|m| m.mutation_id.clone())
        .collect::<Vec<_>>();
    first.local(move |s| s.enqueue(&batch)).await?;
    assert_eq!(wait_for(&first, &ids[0]).await?.stage, Stage::Confirmed);
    assert_eq!(wait_for(&first, &ids[1]).await?.stage, Stage::NeedsInput);
    first.stop().await;
    let second = start()?;
    timeout(
        Duration::from_secs(8),
        second.subscribe().wait_for(|s| s.status == Status::Live),
    )
    .await??;
    for id in ids.into_iter().skip(1) {
        let original = wait_for(&second, &id).await?;
        let candidate = &original.outcome["candidates"][0];
        let choice = if original.outcome["need"] == "match" {
            candidate["releaseGroupId"].clone()
        } else {
            let values = &candidate["prefill"]["values"];
            assert_eq!(values["title"], "Idéal");
            json!({"title":values["title"],"artistCredit":values["artistCredit"],"originalYear":values["originalYear"],"recordingYearStart":null,"recordingYearEnd":null,"releaseType":"album","isLive":false})
        };
        let next = original.answer(Some(choice)).map_err(Error::msg)?;
        let key = next.mutation_id.clone();
        assert!(second.local(move |s| s.answer_capture(&id, &next)).await?);
        let done = wait_for(&second, &key).await?;
        assert_eq!(done.stage, Stage::Confirmed, "{}", done.outcome);
        assert_eq!(done.report, original.report);
    }
    let import = checklist(DOCUMENT, &second.snapshot(), None).map_err(Error::msg)?[0]
        .edit(None)
        .map_err(Error::msg)?;
    let manual=command("album.create",json!({"id":id().map_err(Error::msg)?,"listId":null,"artistCredit":"Manual","title":"Studio","originalYear":1990,"recordingYearStart":null,"recordingYearEnd":null,"releaseType":"album","isLive":false})).map_err(Error::msg)?;
    let keys = [import.mutation_id.clone(), manual.mutation_id.clone()];
    second.local(move |s| s.enqueue(&[import, manual])).await?;
    for key in keys {
        let saved = wait_for(&second, &key).await?;
        assert_eq!(saved.stage, Stage::Confirmed, "{}", saved.outcome);
    }
    assert!(checklist(DOCUMENT, &second.snapshot(), None).map_err(Error::msg)?[0].existing);
    second.stop().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_capture_kinds_and_limits() {
        assert!(
            links(
                "https://open.spotify.com/playlist/42xxsfm4FFyeL8ncoCEXQk",
                None
            )
            .is_err()
        );
        assert!(links("https://invalid.example", None).is_err());
        assert!(
            links(
                "https://spotify.link/example\nhttps://tidal.com/track/12345678",
                Some("list")
            )
            .is_ok_and(|items| items.len() == 2)
        );
        let link = "https://tidal.com/album/12345678\n";
        let mut bad = vec![];
        assert!(batch(&format!("{link}invalid"), None, &mut bad).is_ok_and(|a| a.len() == 1));
        assert_eq!(bad[0].0, "invalid");
        assert!(links(&link.repeat(200), None).is_ok_and(|a| a.len() == 200));
        assert!(links(&link.repeat(201), None).is_err());
    }
}
