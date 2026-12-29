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
    let mut order = services.to_vec();
    order.swap(i, j);
    let order = json!(order);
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
                        v.submit(command(&p.defaults, "serviceOrder", &order));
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
        let services=section("Streaming services")
            .child(muted("Move your preferred services to the top. Hiding an empty field keeps saved links visible."))
            .child(Self::service_fields(d,cx));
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
            let row = line()
                .id(format!("service-{}", s.as_str()))
                .h(px(34.))
                .gap(px(4.))
                .child(div().flex_1().child(name))
                .child(
                    div().mr(px(10.)).child(
                        gpui_cn::Switch::new(format!("visibility-{}", s.as_str()))
                            .accessibility_label(format!("Show {name} field"))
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
            rows = rows.child(row);
        }
        rows
    }
}
