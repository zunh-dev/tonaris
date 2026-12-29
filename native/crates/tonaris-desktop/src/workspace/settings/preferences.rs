use super::super::controls::Choices;
use super::*;
use gpui_kit::TestSupportExt as _;
use tonaris_sync::core::{links::services_in_order, wire::Service};

fn command(defaults: &Value, key: &str, value: &Value) -> Option<wire::Mutation> {
    let name = match key {
        "serviceOrder" => "defaults.setServiceOrder",
        "hiddenServices" => "defaults.setHiddenServices",
        "linkTarget" => "defaults.setLinkTarget",
        "layout" => {
            let change = super::super::display::layout_choice(value.as_str()?, true);
            return page::patch(None, defaults, change);
        }
        _ => return page::patch(None, defaults, json!({(key):value})),
    };
    (&defaults[key] != value)
        .then(|| page::edit(name, json!({(key):value}), json!({(key):defaults[key]})))?
}
fn choices(d: &Value, key: &'static str, options: Choices, cx: &Context<'_, Workspace>) -> Div {
    let selected = match key {
        "layout" if d["gatefold"] == true => "gatefold",
        "grouped" => {
            if d[key] == true {
                "true"
            } else {
                "false"
            }
        }
        _ => d[key].as_str().unwrap_or_default(),
    };
    options.group(key, selected, cx, move |v, value, _, _| {
        if let Some(p) = &v.page {
            let value = if key == "grouped" {
                json!(value == "true")
            } else {
                json!(value)
            };
            v.submit(command(&p.defaults, key, &value));
        }
    })
}
fn section(name: &str) -> Div {
    column()
        .gap(px(12.))
        .flex_shrink_0()
        .child(title(name).text_size(px(15.)).line_height(px(22.)))
}
fn sorting(d: &Value, list: bool, cx: &Context<'_, Workspace>) -> Div {
    let (heading, sort, dir, layout) = if list {
        (
            "Lists and Unsorted",
            "listSortMode",
            "listSortDir",
            "layout",
        )
    } else {
        (
            "Folders and Collection",
            "folderSortMode",
            "folderSortDir",
            "folderLayout",
        )
    };
    section(heading)
        .child(choices(d, sort, Choices::Sort(list), cx))
        .when(d[sort] != "manual", |view| {
            view.child(choices(d, dir, Choices::Direction, cx))
        })
        .when(list, |view| {
            view.child(choices(d, "grouped", Choices::Grouping, cx))
        })
        .child(choices(d, layout, Choices::Layout(list), cx))
}
struct ServiceDrag(Service);

fn move_service(defaults: &Value, source: &Service, target: &Service) -> Option<wire::Mutation> {
    let current: Vec<Service> =
        serde_json::from_value(defaults["serviceOrder"].clone()).unwrap_or_default();
    let mut order = services_in_order(&current);
    let from = order.iter().position(|s| *s == source)?;
    let to = order.iter().position(|s| *s == target)?;
    if from == to {
        return None;
    }
    let item = order.remove(from);
    order.insert(to, item);
    command(defaults, "serviceOrder", &json!(order))
}

fn grip(service: &Service) -> impl IntoElement {
    let name = super::super::service::label(service);
    let dots = || {
        column().gap(px(2.)).children((0..3).map(|_| {
            div()
                .size(px(3.))
                .rounded_full()
                .bg(rgb(style::FG_TERTIARY))
        }))
    };
    line()
        .id(format!("drag-{}", service.as_str()))
        .size(px(26.))
        .gap(px(2.))
        .justify_center()
        .rounded(px(5.))
        .cursor_grab()
        .hover(|h| h.bg(rgb(style::BG_HOVER)))
        .tooltip(move |_, cx| gpui_cn::Tooltip::build(format!("Drag to move {name}"), cx))
        .child(dots())
        .child(dots())
        .on_drag(ServiceDrag(service.clone()), move |_, _, _, cx| {
            cx.new(|_| super::super::moves::Label(name.into()))
        })
        .test_support()
}

fn reorder(
    services: &[&Service],
    i: usize,
    down: bool,
    cx: &Context<'_, Workspace>,
) -> impl IntoElement {
    let name = super::super::service::label(services[i]);
    let j = if down {
        (i + 1).min(services.len() - 1)
    } else {
        i.saturating_sub(1)
    };
    let enabled = i != j;
    let (source, target) = (services[i].clone(), services[j].clone());
    let (direction, icon) = if down {
        ("down", "ArrowDown")
    } else {
        ("up", "ArrowUp")
    };
    let label = format!("Move {name} {direction}");
    div()
        .id(format!("move-{}-{direction}", services[i].as_str()))
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .justify_center()
        .size(px(26.))
        .rounded(px(5.))
        .focusable()
        .tab_stop(enabled)
        .focus_visible(|h| h.border_2().border_color(rgb(style::FOCUS)))
        .child(style::icon(icon, style::FG_SECONDARY).size(px(14.)))
        .when(!enabled, |d| {
            d.opacity(0.35)
                .a11y_synthetic_children(|n| n.parent_node().set_disabled())
        })
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(|h| h.bg(rgb(style::BG_HOVER)))
                .tooltip(move |_, cx| gpui_cn::Tooltip::build(label.clone(), cx))
                .on_click(cx.listener(move |v, _, _, _| {
                    if let Some(p) = &v.page {
                        v.submit(move_service(&p.defaults, &source, &target));
                    }
                }))
        })
        .test_support()
}
impl Workspace {
    pub(super) fn preferences(&self, body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(p) = &self.page else { return body };
        let d = &p.defaults;
        let intro = "Changes save automatically. To restore these settings in a folder or list, open Display and choose Use account defaults.";
        let links=section("Links").child(choices(d,"linkTarget",Choices::Links,cx))
            .child(muted("App opens links in installed streaming apps. YouTube Music always opens in your browser."));
        let modifier = if cfg!(target_os = "macos") {
            "Option"
        } else {
            "Alt"
        };
        let services = section("Streaming services")
            .child(muted(format!("Drag to reorder or press {modifier}+↑ or {modifier}+↓ on a service. Hiding a field keeps saved links visible.")))
            .child(Self::service_fields(d, cx));
        body.gap(px(30.))
            .max_w(px(384.))
            .child(super::super::content::note(intro).line_height(px(20.)))
            .child(
                self.reveal
                    .group("list-settings", sorting(d, true, cx), &self.scroll, cx),
            )
            .child(
                self.reveal
                    .group("folder-settings", sorting(d, false, cx), &self.scroll, cx),
            )
            .child(self.reveal.group("link-settings", links, &self.scroll, cx))
            .child(
                self.reveal
                    .group("service-settings", services, &self.scroll, cx),
            )
    }
    fn service_fields(d: &Value, cx: &Context<'_, Self>) -> Div {
        let current: Vec<Service> =
            serde_json::from_value(d["serviceOrder"].clone()).unwrap_or_default();
        let services = services_in_order(&current);
        let hidden: Vec<Service> =
            serde_json::from_value(d["hiddenServices"].clone()).unwrap_or_default();
        let mut rows = column().gap(px(4.));
        for (i, s) in services.iter().enumerate() {
            let name = super::super::service::label(s);
            let mut next = hidden.clone();
            let off = next.contains(s);
            if off {
                next.retain(|v| v != *s);
            } else {
                next.push((*s).clone());
            }
            let target = (*s).clone();
            let up = services[i.saturating_sub(1)].clone();
            let down = services[(i + 1).min(services.len() - 1)].clone();
            let source = target.clone();
            let row = line()
                .id(format!("service-{}", s.as_str()))
                .rounded(px(5.))
                .drag_over::<ServiceDrag>(move |d, drag, _, _| {
                    if drag.0 == target {
                        d
                    } else {
                        d.bg(rgb(style::BG_SELECTED))
                    }
                })
                .on_drop(cx.listener(move |v, drag: &ServiceDrag, _, cx| {
                    cx.stop_propagation();
                    if let Some(p) = &v.page {
                        v.submit(move_service(&p.defaults, &drag.0, &source));
                    }
                }))
                .on_key_down(cx.listener({
                    let service = (*s).clone();
                    move |v, event: &gpui_kit::KeyDownEvent, _, cx| {
                        let mods = event.keystroke.modifiers;
                        if !mods.alt || mods.shift || mods.platform || mods.control {
                            return;
                        }
                        let target = match event.keystroke.key.as_str() {
                            "up" => &up,
                            "down" => &down,
                            _ => return,
                        };
                        cx.stop_propagation();
                        if let Some(p) = &v.page {
                            v.submit(move_service(&p.defaults, &service, target));
                        }
                    }
                }))
                .h(px(34.))
                .gap(px(4.))
                .child(grip(s))
                .child(div().flex_1().child(name))
                .child(
                    div().mr(px(10.)).child(
                        gpui_cn::Switch::new(format!("visibility-{}", s.as_str()))
                            .accessibility_label(format!(
                                "Show {name} field, position {} of {}",
                                i + 1,
                                services.len()
                            ))
                            .checked(!off)
                            .on_change(cx.listener(move |v, _: &bool, _, _| {
                                if let Some(p) = &v.page {
                                    v.submit(command(&p.defaults, "hiddenServices", &json!(next)));
                                }
                            })),
                    ),
                )
                .child(reorder(&services, i, false, cx))
                .child(reorder(&services, i, true, cx));
            rows = rows.child(row.test_support());
        }
        rows
    }
}
