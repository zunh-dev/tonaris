use std::collections::HashSet;
use tonaris_core::{
    icons,
    tables::{DRAWINGS, ICON_KINDS, SHELVES},
};

#[test]
fn names_and_neighbors() -> Result<(), &'static str> {
    assert!(icons::search("no such genre 777", None).is_none());
    let found = icons::search("spiral", None).ok_or("missing spiral")?;
    assert!(found.entry.is_none());
    assert_eq!(found.best.first(), Some(&"spiral"));
    assert!(found.related.contains(&"eye"));
    let genre = icons::search("free", Some("jazz")).ok_or("missing free jazz")?;
    assert_eq!(genre.entry.map(|e| e.label), Some("Free jazz"));
    assert_eq!(
        genre.best,
        icons::suggestions(&["Jazz", "Free", "The New Texturalists"])
    );
    assert!(genre.related.iter().all(|i| !genre.best.contains(i)));
    Ok(())
}

#[test]
fn desktop_catalog_covers_each_drawing_once() {
    let all: Vec<_> = ICON_KINDS
        .iter()
        .flat_map(|(_, icons)| icons.iter().copied())
        .collect();
    let unique: HashSet<_> = all.iter().copied().collect();
    assert_eq!(all.len(), 120);
    assert_eq!(unique.len(), DRAWINGS.len());
    assert_eq!(SHELVES.len(), 13);
    for (_, label, icons) in SHELVES {
        assert!(!label.is_empty() && !icons.is_empty());
        assert!(icons.iter().all(|k| unique.contains(k)));
    }
    for drawing in DRAWINGS {
        assert!(unique.contains(drawing.icon));
        assert!(!drawing.label.is_empty() && drawing.suits.len() <= 4);
    }
}
