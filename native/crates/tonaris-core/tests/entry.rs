use serde::Deserialize;
use serde_json::{Value, json};
use tonaris_core::{
    description::{Block, Run, parse},
    import::{Reason, album_list, validate_album},
    links::{Kind, LinkError, app_link, parse_link, same_link, services_in_order},
    normalize::name_key,
    wire::{ReleaseType, Service},
};

type Test = Result<(), Box<dyn std::error::Error>>;
#[derive(Deserialize)]
struct Links {
    albums: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    links: Vec<Saved>,
    order: Vec<Service>,
    services: Vec<Service>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    service: Service,
    url: String,
    app_url: Option<String>,
}
#[test]
fn service_destinations() -> Test {
    let cases: Links = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/service-links.json"
    ))?;
    for album in cases.albums {
        let order: Vec<_> = services_in_order(&album.order)
            .into_iter()
            .filter(|s| album.links.iter().any(|link| link.service == **s))
            .cloned()
            .collect();
        assert_eq!(order, album.services);
        for link in &album.links {
            assert_eq!(app_link(&link.url), link.app_url);
            assert_eq!(
                parse_link(&link.url).ok().map(|p| p.service),
                Some(link.service.clone())
            );
        }
    }
    Ok(())
}

#[test]
fn canonical_links() -> Test {
    let store =
        parse_link("https://www.qobuz.com/fr-fr/album/my-record/abc123").map_err(|_| "Qobuz")?;
    assert_eq!(store.slug.as_deref(), Some("my-record"));
    assert_eq!(store.locale.as_deref(), Some("fr-fr"));
    let apple =
        parse_link("https://music.apple.com/US/album/42?i=45").map_err(|_| "Apple Music")?;
    assert_eq!(apple.storefront.as_deref(), Some("us"));
    for (input, canonical, target) in [
        (
            "spotify:playlist:1KQ1Pf4ikoK1jBbOtOHvOv",
            "https://open.spotify.com/playlist/1KQ1Pf4ikoK1jBbOtOHvOv",
            "spotify:playlist:1KQ1Pf4ikoK1jBbOtOHvOv",
        ),
        (
            "https://geo.music.apple.com/US/playlist/test/pl.abcdefgh?x=3",
            "https://music.apple.com/us/playlist/pl.abcdefgh",
            "music://music.apple.com/us/playlist/pl.abcdefgh",
        ),
        (
            "http://www.qobuz.com/fr-fr/playlists/mine/123",
            "https://open.qobuz.com/playlist/123",
            "qobuzapp://playlist/123",
        ),
        (
            "https://listen.tidal.com/browse/playlist/019b99af-1234-7100-a123-123456789ABC/u",
            "https://tidal.com/playlist/019b99af-1234-7100-a123-123456789abc",
            "tidal://playlist/019b99af-1234-7100-a123-123456789abc",
        ),
    ] {
        let parsed = parse_link(input).map_err(|_| "invalid link")?;
        assert_eq!(parsed.kind, Kind::Playlist);
        assert_eq!(parsed.url, canonical);
        assert_eq!(app_link(input).as_deref(), Some(target));
        assert!(same_link(
            &parsed,
            &parse_link(canonical).map_err(|_| "failed to parse canonical")?
        ));
    }
    let youtube = "https://music.youtube.com/playlist?list=PLabcdefghij123456";
    assert_eq!(parse_link(youtube).map(|p| p.kind), Ok(Kind::Playlist));
    assert_eq!(app_link(youtube), None);
    assert_eq!(
        parse_link("http://spotify.link/test#abc"),
        Err(LinkError::Short("https://spotify.link/test".into()))
    );
    for bad in [
        "https://a@tidal.com/album/42",
        "https://open.spotify.com/album/42",
        "https://tidal.com:8443/album/42",
        "https://example.com/album/1",
        "https://music.youtube.com/watch?v=abc",
    ] {
        assert_eq!(parse_link(bad), Err(LinkError::Unsupported));
    }
    Ok(())
}

#[test]
fn hostile_text_is_inert() -> Test {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../../packages/domain/fixtures/adversarial.json"
    ))?;
    for key in ["xss", "injection"] {
        for case in cases[key].as_array().ok_or("no input")? {
            let s = case.as_str().ok_or("not text")?;
            assert_eq!(
                parse(s),
                vec![Block::Paragraph(vec![vec![Run::Text(s.into())]])]
            );
            assert!(parse_link(s).is_err());
        }
    }
    for key in ["names", "emails"] {
        let pair = &cases["confusables"][key];
        assert_ne!(
            name_key(pair[0].as_str().ok_or("first")?),
            name_key(pair[1].as_str().ok_or("second")?)
        );
    }
    Ok(())
}

#[test]
fn rich_text() {
    let blocks = parse(
        "***both***\n\n3. See [wiki](https://a.test/Swans_(band))\n  http://a.test, then\n4. snake_case_name",
    );
    assert_eq!(
        blocks,
        vec![
            Block::Paragraph(vec![vec![Run::Strong(vec![Run::Emphasis(vec![
                Run::Text("both".into())
            ])])]]),
            Block::List {
                ordered: true,
                start: 3,
                items: vec![
                    vec![
                        vec![
                            Run::Text("See ".into()),
                            Run::Link {
                                href: "https://a.test/Swans_(band)".into(),
                                label: vec![Run::Text("wiki".into())]
                            }
                        ],
                        vec![
                            Run::Link {
                                href: "http://a.test".into(),
                                label: vec![Run::Text("http://a.test".into())]
                            },
                            Run::Text(", then".into())
                        ]
                    ],
                    vec![vec![Run::Text("snake_case_name".into())]]
                ]
            }
        ]
    );
    for text in [
        "[a](javascript:alert(1))",
        "[a](file:///a)",
        "[a](data:text/html,test)",
        "[a](/relative)",
        "[a](mailto:a@example.com)",
    ] {
        assert_eq!(
            parse(text),
            vec![Block::Paragraph(vec![vec![Run::Text(text.into())]])]
        );
    }
}

#[test]
fn album_lists_are_all_or_nothing() -> Test {
    let first = json!({"title":" Wind ","url":"http://tidal.com/album/42","category":"live_album","release_date":"2000-02-29"});
    let input = |second: &Value| {
        json!({"artist":{"name":"Breeze"},"provider":"tidal","albums":[first,second]}).to_string()
    };
    let mut second = json!({"title":"Rain","url":"https://tidal.com/album/43","release_date":"2020-06","artist":{"name":"Sky"}});
    let good = album_list(&input(&second)).map_err(|_| "refused valid list")?;
    assert_eq!(good[0].details.artist_credit, "Breeze");
    assert_eq!(good[0].details.title, "Wind");
    assert_eq!(good[0].details.release_type, Some(ReleaseType::Album));
    assert_eq!(good[0].details.is_live, Some(true));
    assert_eq!(good[1].details.artist_credit, "Sky");
    let mut details = good[0].details.clone();
    details.original_year = None;
    assert_eq!(validate_album(&details, None), Err(Reason::MissingYear));
    details.recording_year_start = Some(1970);
    assert_eq!(validate_album(&details, None), Ok(()));
    details.recording_year_end = Some(1969);
    assert_eq!(validate_album(&details, None), Err(Reason::Date));
    for (field, bad, reason) in [
        ("title", json!(""), Reason::MissingTitle),
        ("title", json!("\u{feff} "), Reason::MissingTitle),
        ("artist", json!({"name":" "}), Reason::MissingArtist),
        ("title", json!("🎹".repeat(1_001)), Reason::TooLong),
        (
            "cover",
            json!({"url":"http://private.example/a"}),
            Reason::Artwork,
        ),
        ("release_date", json!("1900-02-29"), Reason::Date),
        (
            "url",
            json!("https://tidal.com/browse/album/42"),
            Reason::Duplicate,
        ),
        (
            "url",
            json!("https://open.qobuz.com/album/123"),
            Reason::Provider,
        ),
        ("url", json!("https://tidal.com/track/1"), Reason::Link),
    ] {
        let previous = second[field].take();
        second[field] = bad;
        let error = album_list(&input(&second))
            .err()
            .ok_or("accepted invalid album")?;
        assert_eq!(error.position, Some(2));
        assert_eq!(error.reason, reason);
        second[field] = previous;
    }
    for bad in [
        json!({"title":"Rain","release_date":"1977"}),
        json!({"title":"Rain","release_date":"1977","url":"https://tidal.com/album/43","artist":["Band"]}),
    ] {
        let error = album_list(&input(&bad))
            .err()
            .ok_or("accepted malformed row")?;
        assert_eq!(error.position, Some(2));
        assert_eq!(error.title.as_deref(), Some("Rain"));
        assert_eq!(error.reason, Reason::Format);
    }
    assert!(album_list(&json!({"artist":["Band"],"albums":[first]}).to_string()).is_err());
    assert!(album_list(&json!({"albums":vec![first;201]}).to_string()).is_err());
    Ok(())
}
