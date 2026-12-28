//! Parse locally. Only the API follows short links and identifies releases (TS-40).
use crate::{normalize::space, tables::MAX_LINK_LENGTH, wire::Service};
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Album,
    Track,
    Playlist,
}
impl Kind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Album => "album",
            Self::Playlist => "playlist",
            Self::Track => "track",
        }
    }
    fn parse(text: &str) -> Option<Self> {
        match text.to_ascii_lowercase().as_str() {
            "album" => Some(Self::Album),
            "track" => Some(Self::Track),
            "playlist" => Some(Self::Playlist),
            _ => None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub service: Service,
    pub kind: Kind,
    pub id: String,
    pub album_id: Option<String>,
    pub storefront: Option<String>,
    pub locale: Option<String>,
    pub slug: Option<String>,
    pub url: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    Short(String),
    Unsupported,
}

pub fn same_link(a: &Parsed, b: &Parsed) -> bool {
    a.service == b.service && a.kind == b.kind && a.id == b.id
}

pub fn services_in_order(order: &[Service]) -> Vec<&Service> {
    let mut result = vec![];
    for service in order.iter().chain(Service::ALL) {
        if Service::ALL.contains(service) && !result.contains(&service) {
            result.push(service);
        }
    }
    result
}

fn valid_digits(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())
}
fn letters(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric())
}
fn locale(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|c| c.is_ascii_alphabetic())
}
fn media_id(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn link(service: Service, kind: Kind, id: &str, url: String) -> Parsed {
    Parsed {
        service,
        kind,
        id: id.into(),
        url,
        storefront: None,
        locale: None,
        slug: None,
        album_id: (kind == Kind::Album).then(|| id.into()),
    }
}
fn standard(service: Service, parts: &[&str]) -> Option<Parsed> {
    let [section, id] = parts else { return None };
    let kind = Kind::parse(section)?;
    let host = match (&service, kind) {
        (Service::Spotify, _) if id.len() == 22 && letters(id) => "open.spotify.com",
        (Service::Qobuz, Kind::Playlist) if valid_digits(id) => "open.qobuz.com",
        (Service::Qobuz, Kind::Album | Kind::Track) if letters(id) => "open.qobuz.com",
        (Service::Tidal, Kind::Playlist) if id.len() == 36 && uuid::Uuid::try_parse(id).is_ok() => {
            "tidal.com"
        }
        (Service::Tidal, Kind::Album | Kind::Track) if valid_digits(id) => "tidal.com",
        _ => return None,
    };
    let key = if service == Service::Spotify {
        (*id).to_owned()
    } else {
        id.to_ascii_lowercase()
    };
    Some(link(
        service,
        kind,
        &key,
        format!("https://{host}/{}/{key}", kind.name()),
    ))
}
fn param(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}
fn apple(url: &Url, mut parts: &[&str]) -> Option<Parsed> {
    let mut base = String::from("https://music.apple.com");
    let mut storefront = None;
    if let [store, rest @ ..] = parts
        && locale(store)
    {
        base.push('/');
        base.push_str(&store.to_ascii_lowercase());
        storefront = Some(store.to_ascii_lowercase());
        parts = rest;
    }
    let ([section, id] | [section, _, id]) = parts else {
        return None;
    };
    let kind = match section.to_ascii_lowercase().as_str() {
        "album" if valid_digits(id) => Kind::Album,
        "song" if valid_digits(id) => Kind::Track,
        "playlist"
            if id.strip_prefix("pl.").is_some_and(|p| {
                (8..=64).contains(&p.len())
                    && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }) =>
        {
            Kind::Playlist
        }
        _ => return None,
    };
    if kind == Kind::Album
        && let Some(song) = param(url, "i")
    {
        if !valid_digits(&song) {
            return None;
        }
        let mut track = link(
            Service::AppleMusic,
            Kind::Track,
            &song,
            format!("{base}/album/{id}?i={song}"),
        );
        track.album_id = Some((*id).into());
        track.storefront = storefront;
        return Some(track);
    }
    let mut parsed = link(
        Service::AppleMusic,
        kind,
        id,
        format!("{base}/{}/{id}", section.to_ascii_lowercase()),
    );
    parsed.storefront = storefront;
    Some(parsed)
}

fn youtube(url: &Url, parts: &[&str]) -> Option<Parsed> {
    let ["playlist" | "watch"] = parts else {
        return None;
    };
    let list = param(url, "list")?;
    let video = param(url, "v");
    if !media_id(&list) || (parts == ["watch"] && video.is_none()) {
        return None;
    }
    let canonical = format!("https://music.youtube.com/playlist?list={list}");
    if list
        .strip_prefix("PL")
        .is_some_and(|s| (16..=32).contains(&s.len()))
        || list
            .strip_prefix("RDCLAK5uy_")
            .is_some_and(|s| s.len() == 33)
    {
        return Some(link(
            Service::YoutubeMusic,
            Kind::Playlist,
            &list,
            canonical,
        ));
    }
    if list.strip_prefix("OLAK5uy_")?.len() != 33 {
        return None;
    }
    if parts == ["playlist"] {
        return Some(link(Service::YoutubeMusic, Kind::Album, &list, canonical));
    }
    let id = video.filter(|s| s.len() == 11 && media_id(s))?;
    let mut track = link(Service::YoutubeMusic, Kind::Track, &id, canonical);
    track.album_id = Some(list);
    Some(track)
}

fn qobuz_store(parts: &[&str]) -> Option<Parsed> {
    let mut store = None;
    let parts = match parts {
        [lang, tail @ ..]
            if lang
                .split_once('-')
                .is_some_and(|(a, b)| locale(a) && locale(b)) =>
        {
            store = Some(lang.to_ascii_lowercase());
            tail
        }
        _ => parts,
    };
    let [kind, slug, id] = parts else { return None };
    let section = match kind.to_ascii_lowercase().as_str() {
        "album" => "album",
        "playlists" => "playlist",
        _ => return None,
    };
    let mut parsed = standard(Service::Qobuz, &[section, id])?;
    if parsed.kind == Kind::Album {
        parsed.locale = store;
        parsed.slug = Some((*slug).into());
    }
    Some(parsed)
}

/// # Errors
/// A recognized short link needs resolution on the API. Other refusals are unsupported.
pub fn parse_link(input: &str) -> Result<Parsed, LinkError> {
    let text = input.trim_matches(space);
    if text.encode_utf16().count() > MAX_LINK_LENGTH {
        return Err(LinkError::Unsupported);
    }
    if let Some((scheme, body)) = text.split_once(':')
        && scheme.eq_ignore_ascii_case("spotify")
    {
        return standard(Service::Spotify, &body.split(':').collect::<Vec<_>>())
            .ok_or(LinkError::Unsupported);
    }
    let mut url = Url::parse(text).map_err(|_| LinkError::Unsupported)?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(LinkError::Unsupported);
    }
    let path = url
        .path()
        .split('/')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    let parts = path.as_slice();
    match url.host_str().ok_or(LinkError::Unsupported)? {
        "spotify.link" | "spotify.app.link" => {
            url.set_scheme("https")
                .map_err(|()| LinkError::Unsupported)?;
            url.set_fragment(None);
            return Err(LinkError::Short(url.into()));
        }
        "open.spotify.com" => standard(
            Service::Spotify,
            match parts {
                [intl, tail @ ..] if intl.to_ascii_lowercase().starts_with("intl-") => tail,
                _ => parts,
            },
        ),
        "music.apple.com" | "geo.music.apple.com" => apple(&url, parts),
        "play.qobuz.com" | "open.qobuz.com" => standard(Service::Qobuz, parts),
        "www.qobuz.com" | "qobuz.com" => qobuz_store(parts),
        "tidal.com" | "www.tidal.com" | "listen.tidal.com" => {
            let p = match parts {
                [s, tail @ ..] if s.eq_ignore_ascii_case("browse") => tail,
                _ => parts,
            };
            standard(
                Service::Tidal,
                match p {
                    [tail @ .., s] if s.eq_ignore_ascii_case("u") => tail,
                    _ => p,
                },
            )
        }
        "music.youtube.com" | "www.youtube.com" | "youtube.com" | "m.youtube.com" => {
            youtube(&url, parts)
        }
        _ => None,
    }
    .ok_or(LinkError::Unsupported)
}

pub fn app_link(url: &str) -> Option<String> {
    let link = parse_link(url).ok()?;
    let kind = link.kind.name();
    let id = &link.id;
    Some(match link.service {
        Service::Spotify => format!("spotify:{kind}:{id}"),
        Service::AppleMusic => link.url.replacen("https:", "music:", 1),
        Service::Qobuz => format!("qobuzapp://{kind}/{id}"),
        Service::Tidal => format!("tidal://{kind}/{id}"),
        _ => return None,
    })
}
