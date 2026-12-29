//! The web map's unit disk. The camera moves independently of topology and label sampling.
use crate::{
    navigation::{Camera, Catalog, Item},
    style,
    workspace::content::units,
};
use std::sync::Arc;
use std::{
    collections::{HashMap, HashSet},
    f32::consts::{PI, TAU},
};
use tonaris_sync::core::{
    normalize::{SearchText, latin_key},
    search::rank,
    wire::ContainerColor,
};
pub struct Branch {
    pub id: String,
    pub color: u32,
    pub parent: Option<usize>,
    pub lists: usize,
    pub folders: usize,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    name: SearchText,
    pub folder: bool,
    level: usize,
    leaves: usize,
    children: Vec<usize>,
    width: f32,
}
#[derive(Default)]
pub struct Disk {
    pub branches: Vec<Branch>,
    order: Vec<usize>,
    levels: usize,
    pub automatic: bool,
    pub show: bool,
    pub folders: usize,
    pub lists: usize,
}
impl Disk {
    pub fn new(catalog: &Catalog, center: Option<&str>, show: bool) -> Self {
        use ContainerColor::{Amber, Blue, Green, Orange, Pink, Red, Teal, Violet};
        let palette = [Blue, Orange, Green, Violet, Red, Teal, Amber, Pink];
        let Some(root) = catalog.items.get(center.unwrap_or("root")) else {
            return Self::default();
        };
        let automatic = center.is_some()
            && !root.children.is_empty()
            && root
                .children
                .iter()
                .all(|id| catalog.items.get(id).is_some_and(Item::albums));
        let mut disk = Self {
            automatic,
            show: show || automatic,
            ..Self::default()
        };
        let mut roots = vec![];
        for id in &root.children {
            let Some(item) = catalog.items.get(id) else {
                continue;
            };
            if item.albums() {
                disk.lists += 1;
                if !disk.show {
                    continue;
                }
            }
            let tint = if center.is_some() && root.color != style::FG_SECONDARY {
                root.color
            } else {
                style::folder(Some(&palette[roots.len() % palette.len()]))
            };
            let key = disk.collect(catalog, item, None, tint, 1);
            let branch = &disk.branches[key];
            disk.folders += branch.folders + usize::from(item.folder());
            disk.lists += branch.lists;
            roots.push(key);
        }
        disk.spread(&roots, 0., TAU, true);
        disk.order = (0..disk.branches.len()).collect();
        disk.order.sort_by_key(|&n| disk.branches[n].level);
        disk
    }
    fn collect(
        &mut self,
        catalog: &Catalog,
        item: &Item,
        parent: Option<usize>,
        inherited: u32,
        level: usize,
    ) -> usize {
        let color = if item.color == style::FG_SECONDARY {
            inherited
        } else {
            item.color
        };
        self.levels = self.levels.max(level);
        let index = self.branches.len();
        let folder = item.folder();
        let text_width = item
            .name
            .chars()
            .try_fold(0_f32, |w, c| {
                if w > 170. {
                    None
                } else {
                    Some(w + if c.is_ascii() { 7. } else { 12. })
                }
            })
            .unwrap_or(170.);
        self.branches.push(Branch {
            id: item.id.clone(),
            name: SearchText::new(&item.name),
            parent,
            color,
            level,
            folder,
            children: vec![],
            leaves: 0,
            lists: 0,
            folders: 0,
            x: 0.,
            y: 0.,
            angle: 0.,
            width: (text_width + if folder { 56. } else { 34. }).min(170.),
        });
        for id in &item.children {
            let Some(next) = catalog.items.get(id) else {
                continue;
            };
            if next.albums() {
                self.branches[index].lists += 1;
                if !self.show {
                    continue;
                }
            }
            let n = self.collect(catalog, next, Some(index), color, level + 1);
            self.branches[index].children.push(n);
            self.branches[index].lists += self.branches[n].lists;
            self.branches[index].folders += self.branches[n].folders + usize::from(next.folder());
            self.branches[index].leaves += self.branches[n].leaves;
        }
        self.branches[index].leaves = self.branches[index].leaves.max(1);
        index
    }
    fn spread(&mut self, ids: &[usize], center: f32, arc: f32, root: bool) {
        if ids.is_empty() {
            return;
        }
        let count = units(ids.len());
        let total = units(ids.iter().map(|&i| self.branches[i].leaves).sum());
        let width = |leaves| {
            if root {
                arc * (1. / count + units(leaves) / total) * 0.5
            } else {
                arc * units(leaves) / total
            }
        };
        let mut start = if root {
            -width(self.branches[ids[0]].leaves) * 0.5
        } else {
            arc.mul_add(-0.5, center)
        };
        for &i in ids {
            let b = &mut self.branches[i];
            let span = width(b.leaves);
            let angle = f32::mul_add(span, 0.5, start);
            let radius = if self.levels == 1 {
                0.86
            } else if !b.folder || (!self.show && b.level > 1 && b.children.is_empty()) {
                1.
            } else {
                0.46 + 0.54 * units(b.level - 1) / units(self.levels - 1)
            };
            b.angle = angle;
            b.x = angle.cos() * radius;
            b.y = angle.sin() * radius;
            let children = std::mem::take(&mut b.children);
            self.spread(&children, angle, span.min(PI * 0.86), false);
            start += span;
        }
    }
    // Prefer a nearby node in the requested direction, then the least sideways travel.
    pub fn adjacent(&self, start: Option<usize>, key: &str) -> Option<usize> {
        let (x, y) = start
            .and_then(|i| self.branches.get(i))
            .map_or((0., 0.), |b| (b.x, b.y));
        self.branches
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let (dx, dy) = (b.x - x, b.y - y);
                let (along, across) = match key {
                    "right" => (dx, dy),
                    "left" => (-dx, dy),
                    "down" => (dy, dx),
                    _ => (-dy, dx),
                };
                (along > 0.0001).then_some((i, across.abs().mul_add(2., along)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|pair| pair.0)
            .or(start)
    }
    pub fn search(&self, query: &str) -> Vec<usize> {
        if query.is_empty() {
            return vec![];
        }
        let hits = rank(
            self.branches.iter().map(|b| (b.id.as_str(), &b.name, None)),
            &latin_key(query),
            usize::MAX,
        );
        let lookup = self
            .branches
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id.as_str(), i))
            .collect::<HashMap<_, _>>();
        hits.ids
            .iter()
            .filter_map(|id| lookup.get(id).copied())
            .collect()
    }
    pub fn path(&self, mut target: Option<usize>) -> Vec<usize> {
        let mut result = vec![];
        while let Some(i) = target {
            let Some(b) = self.branches.get(i) else { break };
            result.push(i);
            target = b.parent;
        }
        result
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Frame {
    pub width: f32,
    pub height: f32,
    pub rx: f32,
    pub ry: f32,
}
impl Frame {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            rx: width
                .mul_add(
                    0.5,
                    -(width * if width < 520. { 0.14 } else { 0.18 }).min(104.),
                )
                .max(46.),
            ry: height.mul_add(0.5, -36.).max(46.),
        }
    }
    pub fn origin(self, camera: Camera) -> (f32, f32) {
        (
            (camera.x * self.rx).mul_add(-camera.zoom, self.width * 0.5),
            (camera.y * self.ry).mul_add(-camera.zoom, self.height * 0.5),
        )
    }
}
#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
}
impl Rect {
    fn overlaps(self, other: Self) -> bool {
        (self.y - other.y).abs() < 33.
            && self.x < other.x + other.w + 3.
            && other.x < self.x + self.w + 3.
    }
}
#[derive(Default)]
struct Slots(HashMap<(i32, i32), Vec<Rect>>);
#[allow(clippy::cast_possible_truncation)]
fn cell(x: f32, y: f32, size: f32) -> (i32, i32) {
    ((x / size).round() as i32, (y / size).round() as i32)
}
impl Slots {
    fn reserve(&mut self, x: f32, y: f32, w: f32) -> bool {
        if x < 37. && x + w > -37. && y.abs() < 50. {
            return false;
        }
        let rect = Rect { x, y, w };
        let (column, row) = cell(x, y, 64.);
        let (end, _) = cell(x + w, y, 64.);
        for col in column - 1..=end + 1 {
            for line in row - 1..=row + 1 {
                if self
                    .0
                    .get(&(col, line))
                    .is_some_and(|v| v.iter().any(|r| r.overlaps(rect)))
                {
                    return false;
                }
            }
        }
        for col in column..=end {
            self.0.entry((col, row)).or_default().push(rect);
        }
        true
    }
}
pub struct Mark {
    pub index: usize,
    pub x: f32,
    pub y: f32,
    pub left: f32,
    pub width: f32,
    pub background: bool,
}
pub struct Plot {
    pub frame: Frame,
    pub zoom: f32,
    pub disk: Arc<Disk>,
    pub priority: Option<usize>,
    pub marks: Vec<Mark>,
}
impl Plot {
    pub fn new(disk: Arc<Disk>, frame: Frame, zoom: f32, priority: Option<usize>) -> Self {
        let mut slots = Slots::default();
        let mut dots = HashSet::new();
        let mut background = HashSet::new();
        let mut marks = vec![];
        let path = disk.path(priority);
        for &index in path.iter().chain(&disk.order) {
            let b = &disk.branches[index];
            let (x, y) = (b.x * frame.rx * zoom, b.y * frame.ry * zoom);
            if !dots.insert(cell(x, y, 6.)) {
                continue;
            }
            let coarse = (b.parent, cell(b.x * frame.rx, b.y * frame.ry, 6.));
            let room = (frame.width * zoom).mul_add(0.5, -x.abs());
            let mut width = b.width.min(if b.folder {
                2.0f32.mul_add(room, -4.)
            } else {
                room + 11.
            });
            let mut left = if b.folder {
                f32::mul_add(width, -0.5, x)
            } else if x < 0. {
                x - width + 15.
            } else {
                x - 15.
            };
            if width < b.width.min(56.) || !slots.reserve(left, y, width) {
                left = x - 15.;
                width = if slots.reserve(left, y, 30.) { 30. } else { 0. };
            }
            marks.push(Mark {
                index,
                x,
                y,
                left,
                width,
                background: background.insert(coarse),
            });
        }
        Self {
            frame,
            zoom,
            disk,
            priority,
            marks,
        }
    }
    pub fn labels(&self, camera: Camera) -> impl Iterator<Item = (usize, f32, f32, f32)> {
        let (ox, oy) = self.frame.origin(camera);
        self.marks.iter().filter_map(move |m| {
            let (x, y) = (m.x + ox, m.y + oy);
            if m.width < 1.
                || x < 15.
                || y < 15.
                || x + 15. > self.frame.width
                || y + 15. > self.frame.height
            {
                return None;
            }
            let left = m.left + ox;
            let (left, w) = if left < 0. || left + m.width > self.frame.width {
                (x - 15., 30.)
            } else {
                (left, m.width)
            };
            Some((m.index, left, y - 15., w))
        })
    }
}
