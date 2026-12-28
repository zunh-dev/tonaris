//! Validate an album-list document before constructing any mutations (FR-02.13).
use crate::{
    links::{Kind, parse_link},
    tables::{MAX_ALBUM_TEXT_LENGTH, MAX_BATCH_ITEMS, MAX_LINK_LENGTH},
    wire::{CommandAlbumImportArgsDetails as Details, ReleaseType, Service},
};
use serde::{Deserialize, Deserializer};
use std::collections::HashSet;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub details: Details,
    pub service: Service,
    pub link: String,
    pub artwork_url: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Format,
    Count,
    MissingTitle,
    MissingArtist,
    MissingYear,
    Date,
    TooLong,
    Artwork,
    Link,
    Duplicate,
    Provider,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid {
    pub position: Option<usize>,
    pub reason: Reason,
}

fn secure_artwork(raw: &str) -> bool {
    raw.encode_utf16().count() <= MAX_LINK_LENGTH
        && Url::parse(raw).is_ok_and(|url| {
            url.scheme() == "https"
                && url.has_host()
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
        })
}

/// # Errors
/// Returns the first local field error. The API checks account capacity on save.
pub fn validate_album(details: &Details, artwork: Option<&str>) -> Result<(), Reason> {
    if details.title.trim().is_empty() {
        return Err(Reason::MissingTitle);
    }
    if details.artist_credit.trim().is_empty() {
        return Err(Reason::MissingArtist);
    }
    if details.original_year.is_none() && details.recording_year_start.is_none() {
        return Err(Reason::MissingYear);
    }
    if [details.title.as_str(), &details.artist_credit]
        .iter()
        .any(|s| s.chars().count() > MAX_ALBUM_TEXT_LENGTH)
    {
        return Err(Reason::TooLong);
    }
    if [
        details.original_year,
        details.recording_year_start,
        details.recording_year_end,
    ]
    .into_iter()
    .flatten()
    .any(|year| !(1..=9999).contains(&year))
        || details
            .recording_year_start
            .zip(details.recording_year_end)
            .is_some_and(|(start, end)| start > end)
    {
        return Err(Reason::Date);
    }
    if artwork.is_some_and(|raw| !secure_artwork(raw)) {
        return Err(Reason::Artwork);
    }
    Ok(())
}

// The source accepts absence, but not a null artist, category or provider.
fn optional<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}
#[derive(Deserialize)]
struct Artist {
    name: String,
}
#[derive(Deserialize)]
struct Cover {
    url: String,
}
#[derive(Deserialize)]
struct Document {
    #[serde(default, deserialize_with = "optional")]
    artist: Option<Artist>,
    #[serde(default, deserialize_with = "optional")]
    provider: Option<Service>,
    albums: Vec<Row>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Category {
    StudioAlbum,
    LiveAlbum,
    Ep,
    Single,
    Compilation,
}
#[derive(Deserialize)]
struct Row {
    title: String,
    release_date: String,
    url: String,
    cover: Option<Cover>,
    #[serde(default, deserialize_with = "optional")]
    category: Option<Category>,
    #[serde(default, deserialize_with = "optional")]
    artist: Option<Artist>,
}

fn year(date: &str) -> Option<u64> {
    let mut parts = date.trim().split('-');
    let number = |raw: &str, size| {
        (raw.len() == size && raw.bytes().all(|c| c.is_ascii_digit()))
            .then(|| raw.parse::<u64>().ok())
            .flatten()
    };
    let y = number(parts.next()?, 4).filter(|v| *v != 0)?;
    if let Some(part) = parts.next() {
        let m = number(part, 2).filter(|v| (1..=12).contains(v))?;
        if let Some(d) = parts.next() {
            let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
            let max = match m {
                2 => 28 + u64::from(leap),
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            if y < 100 || !(1..=max).contains(&number(d, 2)?) || parts.next().is_some() {
                return None;
            }
        }
    }
    Some(y)
}

fn read(row: Row, artist: Option<&Artist>, provider: Option<&Service>) -> Result<Imported, Reason> {
    let (release_type, is_live) = match row.category {
        Some(Category::LiveAlbum) => (Some(ReleaseType::Album), Some(true)),
        Some(Category::StudioAlbum) => (Some(ReleaseType::Album), Some(false)),
        Some(Category::Single) => (Some(ReleaseType::Single), None),
        Some(Category::Ep) => (Some(ReleaseType::Ep), None),
        Some(Category::Compilation) => (Some(ReleaseType::Compilation), None),
        None => (None, None),
    };
    let artwork_url = row
        .cover
        .map(|c| c.url.trim().to_owned())
        .filter(|s| !s.is_empty());
    let details = Details {
        title: row.title.trim().into(),
        artist_credit: row
            .artist
            .as_ref()
            .or(artist)
            .map_or("", |a| a.name.trim())
            .into(),
        original_year: Some(year(&row.release_date).ok_or(Reason::Date)?),
        recording_year_start: None,
        recording_year_end: None,
        release_type,
        is_live,
    };
    validate_album(&details, artwork_url.as_deref())?;
    let parsed = parse_link(&row.url).map_err(|_| Reason::Link)?;
    if parsed.kind != Kind::Album {
        return Err(Reason::Link);
    }
    if provider.is_some_and(|service| *service != parsed.service) {
        return Err(Reason::Provider);
    }
    Ok(Imported {
        details,
        service: parsed.service,
        link: parsed.url,
        artwork_url,
    })
}

/// # Errors
/// Invalid input rejects the whole list. Row numbers start at one.
pub fn album_list(text: &str) -> Result<Vec<Imported>, Invalid> {
    let doc: Document = serde_json::from_str(text).map_err(|_| Invalid {
        position: None,
        reason: Reason::Format,
    })?;
    if !(1..=MAX_BATCH_ITEMS).contains(&doc.albums.len()) {
        return Err(Invalid {
            position: None,
            reason: Reason::Count,
        });
    }
    let mut seen = HashSet::new();
    doc.albums
        .into_iter()
        .enumerate()
        .map(|(i, row)| {
            let error = |reason| Invalid {
                position: Some(i + 1),
                reason,
            };
            let album = read(row, doc.artist.as_ref(), doc.provider.as_ref()).map_err(error)?;
            if !seen.insert(album.link.clone()) {
                return Err(error(Reason::Duplicate));
            }
            Ok(album)
        })
        .collect()
}
