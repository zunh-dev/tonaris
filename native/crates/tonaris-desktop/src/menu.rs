// GPUI generates the action types with PartialEq only.
#![allow(clippy::derive_partial_eq_without_eq)]
use gpui_kit::{
    Action as _, App, KeyBinding, Menu, MenuItem, SystemMenuType, Unbind,
    base::input::{IndentInline, OutdentInline},
};

gpui_kit::actions!(
    tonaris,
    [
        Settings, Search, GoBack, GoForward, Sidebar, ToggleEdit, Display, AddAlbums, Minimize,
        Zoom, Help, Quit, Hide, HideOthers, ShowAll
    ]
);

pub fn init(cx: &mut App) {
    let mac = cfg!(target_os = "macos");
    let workspace = Some("Workspace");
    cx.bind_keys([
        // Tab moves between fields. Leave focus traversal and modal containment to Root.
        KeyBinding::new("tab", Unbind(IndentInline.name().into()), Some("Input")),
        KeyBinding::new(
            "shift-tab",
            Unbind(OutdentInline.name().into()),
            Some("Input"),
        ),
        KeyBinding::new(if mac { "cmd-k" } else { "ctrl-k" }, Search, workspace),
        KeyBinding::new(if mac { "cmd-," } else { "ctrl-," }, Settings, workspace),
        KeyBinding::new(if mac { "cmd-[" } else { "alt-left" }, GoBack, workspace),
        KeyBinding::new(
            if mac { "cmd-]" } else { "alt-right" },
            GoForward,
            workspace,
        ),
        KeyBinding::new(if mac { "cmd-q" } else { "ctrl-q" }, Quit, None),
    ]);
    cx.on_action(|_: &Quit, cx| cx.quit());
    if !mac {
        return;
    }
    cx.bind_keys([
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
    ]);
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    let menu = |name: &'static str, items| Menu {
        name: name.into(),
        items,
        disabled: false,
    };
    cx.set_menus(vec![
        menu(
            "Tonaris",
            vec![
                MenuItem::action("Settings…", Settings),
                MenuItem::separator(),
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action("Hide Tonaris", Hide),
                MenuItem::action("Hide Others", HideOthers),
                MenuItem::action("Show All", ShowAll),
                MenuItem::separator(),
                MenuItem::action("Quit Tonaris", Quit),
            ],
        ),
        menu("File", vec![MenuItem::action("Add albums…", AddAlbums)]),
        menu(
            "Edit",
            vec![
                MenuItem::action("Search…", Search),
                MenuItem::action("Toggle editing", ToggleEdit),
            ],
        ),
        menu(
            "View",
            vec![
                MenuItem::action("Back", GoBack),
                MenuItem::action("Forward", GoForward),
                MenuItem::action("Toggle sidebar", Sidebar),
                MenuItem::action("Display…", Display),
            ],
        ),
        menu(
            "Window",
            vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::action("Zoom", Zoom),
            ],
        ),
        menu("Help", vec![MenuItem::action("Tonaris Help", Help)]),
    ]);
}
