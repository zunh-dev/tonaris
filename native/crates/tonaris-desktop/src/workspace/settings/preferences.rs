use super::*;
use tonaris_sync::core::{links::services_in_order, wire::Service};

fn command(defaults: &Value, key: &str, value: &Value) -> Option<wire::Mutation> {
    let name = match key {
        "serviceOrder" => "defaults.setServiceOrder",
        "hiddenServices" => "defaults.setHiddenServices",
        "linkTarget" => "defaults.setLinkTarget",
        "layout" => {
            let change = if value == "gatefold" {
                json!({"gatefold":true,"layout":defaults["layout"]})
            } else {
                json!({"gatefold":false,"layout":value})
            };
            return page::patch(None, defaults, change);
        }
        _ => return page::patch(None, defaults, json!({(key):value})),
    };
    (&defaults[key] != value)
        .then(|| page::edit(name, json!({(key):value}), json!({(key):defaults[key]})))?
}
fn choices(
    d: &Value,
    key: &'static str,
    label: &str,
    items: &[(&str, Value)],
    cx: &Context<'_, Workspace>,
) -> Div {
    let mut group = line()
        .flex_wrap()
        .gap(px(2.))
        .p(px(3.))
        .rounded_md()
        .bg(rgb(style::BG_APP));
    for (name, value) in items {
        let selected = if key == "layout" && d["gatefold"] == true {
            value == "gatefold"
        } else {
            d[key] == *value
        };
        let choice = value.clone();
        let id = format!("{key}-{name}");
        group = group.child(
            press(id, *name, cx, move |v, _, _| {
                if let Some(p) = &v.page {
                    v.submit(command(&p.defaults, key, &choice));
                }
            })
            .aria_selected(selected)
            .when(!selected, |b| {
                b.bg(rgb(style::BG_APP))
                    .text_color(rgb(style::FG_SECONDARY))
            }),
        );
    }
    line()
        .flex_wrap()
        .child(muted(label).w(px(112.)))
        .child(group)
}
fn sorting(d: &Value, list: bool, cx: &Context<'_, Workspace>) -> Div {
    let (sort, dir, first) = if list {
        ("listSortMode", "listSortDir", ("Year", json!("year")))
    } else {
        (
            "folderSortMode",
            "folderSortDir",
            ("Created", json!("created")),
        )
    };
    let mut view = column()
        .gap(px(8.))
        .child(title(if list {
            "Lists and Unsorted"
        } else {
            "Folders and Collection"
        }))
        .child(choices(
            d,
            sort,
            "Sort by",
            &[first, ("Name", json!("name")), ("Manual", json!("manual"))],
            cx,
        ));
    if d[sort] != "manual" {
        let (asc, desc) = if d[sort] == "name" {
            ("A to Z", "Z to A")
        } else {
            ("Oldest first", "Newest first")
        };
        view = view.child(choices(
            d,
            dir,
            "Direction",
            &[(asc, json!("asc")), (desc, json!("desc"))],
            cx,
        ));
    }
    let mut layouts = vec![("Grid", json!("grid")), ("Rows", json!("rows"))];
    if list {
        layouts.push(("Gatefold", json!("gatefold")));
        view = view.child(choices(
            d,
            "grouped",
            "Group by",
            &[("None", json!(false)), ("Release type", json!(true))],
            cx,
        ));
    }
    view.child(choices(
        d,
        if list { "layout" } else { "folderLayout" },
        "Layout",
        &layouts,
        cx,
    ))
}
fn reorder(
    services: &[&Service],
    i: usize,
    j: usize,
    cx: &Context<'_, Workspace>,
) -> impl IntoElement {
    let name = super::super::service::label(services[i]);
    let mut order = services.to_vec();
    order.swap(i, j);
    let order = json!(order);
    let direction = if i < j { "down" } else { "up" };
    press(
        format!("move-{i}-{j}"),
        if i < j { "↓" } else { "↑" },
        cx,
        move |v, _, _| {
            if let Some(p) = &v.page {
                v.submit(command(&p.defaults, "serviceOrder", &order));
            }
        },
    )
    .aria_label(format!("Move {name} {direction}"))
}
fn rule() -> Div {
    div().h(px(1.)).bg(rgb(style::BORDER_SUBTLE)).my(px(3.))
}
impl Workspace {
    pub(super) fn preferences(&self, mut body: Div, cx: &Context<'_, Self>) -> Div {
        let Some(p) = &self.page else { return body };
        let d = &p.defaults;
        body=body.child(muted("Changes save automatically. Folders and lists with their own settings keep them."))
            .child(sorting(d,true,cx)).child(rule()).child(sorting(d,false,cx)).child(rule())
            .child(title("Streaming services"))
            .child(choices(d,"linkTarget","Open links in",&[("Browser",json!("web")),("App",json!("app"))],cx))
            .child(muted("Put your preferred services first. Hiding an empty field leaves saved links visible."));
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
                .child(title(name).flex_1())
                .child(
                    press(
                        format!("visibility-{i}"),
                        if off { "Hidden" } else { "Visible" },
                        cx,
                        move |v, _, _| {
                            if let Some(p) = &v.page {
                                v.submit(command(&p.defaults, "hiddenServices", &json!(next)));
                            }
                        },
                    )
                    .aria_label(format!(
                        "{} {name} field",
                        if off { "Show" } else { "Hide" }
                    ))
                    .w(px(78.)),
                )
                .when(i > 0, |r| r.child(reorder(&services, i, i - 1, cx)))
                .when(i == 0, |r| r.child(div().w(px(30.))))
                .when(i + 1 == services.len(), |r| r.pr(px(38.)))
                .when(i + 1 < services.len(), |r| {
                    r.child(reorder(&services, i, i + 1, cx))
                });
            rows = rows.child(row);
        }
        body.child(rows)
    }
}
