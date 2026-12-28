use proptest::prelude::*;
use tonaris_core::{
    icons,
    ids::{Ids, timestamp},
    position::between,
    tree::{MoveError, Tree, glyph},
    wire::{Container, ContainerColor, ContainerIcon, ContainerKind},
};

fn folder(id: usize, parent: Option<usize>) -> Container {
    Container {
        id: id.to_string(),
        kind: ContainerKind::Folder,
        parent_id: parent.map(|i| i.to_string()),
        extra: std::collections::BTreeMap::new(),
        name: format!("Folder {id}"),
        icon: None,
        description: None,
        color: None,
    }
}

proptest! {
    #[test]
    fn identifiers_sort_by_creation(ticks in proptest::collection::vec(0_u64..4,1..100)){
        let mut ids=Ids::default();
        let mut prev=None;
        for time in ticks{
            let generated=ids.at(time);
            prop_assert!(generated.is_ok());
            if let Ok(id)=generated{
                prop_assert!(timestamp(&id.to_string()).is_some_and(|t|t>=time));
                prop_assert!(prev.is_none_or(|p|p<id));
                prev=Some(id);
            }
        }
    }

    #[test]
    fn arbitrary_insertions(places in proptest::collection::vec(0_usize..200,1..150)){
        let mut keys:Vec<String>=Vec::new();
        for place in places{
            let i=place%(keys.len()+1);
            let key=between(i.checked_sub(1).map(|j|keys[j].as_str()),keys.get(i).map(String::as_str));
            prop_assert!(key.is_some());
            if let Some(position)=key{keys.insert(i,position);}
        }
        prop_assert!(keys.windows(2).all(|p|p[0]<p[1]));
    }

    #[test]
    fn moving_a_branch_counts_every_level(depth in 1_usize..=32,branch in 1_usize..=32){
        let rows:Vec<_>=(0..depth+branch).map(|i|folder(i,if i==depth{None}else{i.checked_sub(1)})).collect();
        let tree=Tree::new(&rows);
        let source=depth.to_string();
        prop_assert_eq!(tree.check_move(&source,Some(&(depth-1).to_string())).is_ok(),depth+branch<=32);
        prop_assert_eq!(tree.check_move(&source,Some(&(depth+branch-1).to_string())),Err(MoveError::Cycle));
    }
}

#[test]
fn counter_rollover() -> Result<(), &'static str> {
    let mut ids = Ids::default();
    let mut prev = ids.at(123)?;
    for _ in 0..5000 {
        let next = ids.at(123)?;
        assert!(next > prev);
        prev = next;
    }
    Ok(())
}

#[test]
fn fractional_vectors() {
    for (a, b, expected) in [
        (None, None, "a0"),
        (None, Some("a0"), "Zz"),
        (Some("a0"), Some("a1"), "a0V"),
        (Some("az"), None, "b00"),
        (Some("a0"), Some("a0V"), "a0G"),
        (Some("Zz"), None, "a0"),
    ] {
        assert_eq!(between(a, b).as_deref(), Some(expected));
    }
    assert_eq!(between(Some("bad key"), None), None);
    assert_eq!(between(Some("a0"), Some("a0")), None);
}
#[test]
fn inherited_color_and_local_glyph() {
    let mut rows = [folder(0, None), folder(1, Some(0))];
    rows[0].color = Some(ContainerColor::Blue);
    rows[0].icon = Some(ContainerIcon::Skull);
    rows[1].kind = ContainerKind::List;
    rows[1].icon = Some(ContainerIcon::Unknown("future".into()));
    assert_eq!(Tree::new(&rows).color("1"), Some(&ContainerColor::Blue));
    assert_eq!(glyph(&rows[0]), "skull");
    assert_eq!(glyph(&rows[1]), "list");
}
#[test]
fn moves_and_renames_check_both_kinds() {
    let mut rows = [folder(0, None), folder(1, None), folder(2, Some(0))];
    rows[1].name = "Jazz".into();
    rows[1].kind = ContainerKind::List;
    rows[2].name = "JAZZ".into();
    let tree = Tree::new(&rows);
    assert_eq!(tree.check_move("1", Some("0")), Err(MoveError::Duplicate));
    assert_eq!(tree.check_name(None, "jazz", Some("1")), Ok(()));
    assert_eq!(tree.check_name(None, " ", None), Err(MoveError::Blank));
    assert_eq!(
        tree.check_name(None, &"a".repeat(201), None),
        Err(MoveError::TooLong)
    );
}

#[test]
fn contextual_suggestions() {
    for (path, label) in [
        (["Metal", "Death"], "Death metal"),
        (["Pop", "Indie"], "Indie pop"),
        (["Метал", "Дум"], "Doom metal"),
        (["Folk", "Indie"], "Indie folk"),
        (["Rock", "Led Zeppelin"], "Rock"),
    ] {
        assert_eq!(icons::guide_for(&path).map(|v| v.label), Some(label));
    }
    assert_eq!(
        icons::find("dea", None).get(..3),
        Some(&["skull", "coffin", "axe"][..])
    );
    assert_eq!(
        icons::suggestions(&["Metal", "Death"]),
        icons::find("Death metal", None)
    );
}
