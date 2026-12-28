//! What a file says about itself: its information, outline and links.

use std::collections::{HashMap, HashSet};

use super::{DEPTH, Object, PageSpace, Pdf};
use crate::engine::{Link, LinkTarget, Metadata, OutlineItem};
use crate::geometry::Point;

/// More outline items than anyone would read.
const MOST_ITEMS: usize = 100_000;

/// Finds where links and outline items lead.
pub(crate) struct Targets {
    pdf: Pdf,
    /// The index of each page by its object number.
    pages: HashMap<i32, usize>,
}

impl Targets {
    pub fn new(pdf: &Pdf) -> Self {
        let mut pages = HashMap::new();
        for (index, page) in pdf.pages().iter().enumerate() {
            if let Some(number) = page.number() {
                pages.entry(number).or_insert(index);
            }
        }
        Self {
            pdf: pdf.clone(),
            pages,
        }
    }

    /// Where a link or outline item leads, by its destination or action.
    fn of(&self, object: &Object) -> Option<LinkTarget> {
        if let Some(destination) = object.get("Dest") {
            return self.destination(&destination, 0);
        }
        let action = object.get("A")?;
        match action.get("S")?.name()?.as_slice() {
            b"GoTo" => self.destination(&action.get("D")?, 0),
            b"URI" => {
                let uri = action.get("URI")?;
                let uri = String::from_utf8_lossy(&uri.bytes()?).trim().to_owned();
                if uri.is_empty() {
                    return None;
                }
                let base = self
                    .pdf
                    .catalog()
                    .get("URI")
                    .and_then(|settings| settings.get("Base")?.bytes());
                Some(LinkTarget::Uri(match base {
                    Some(base) if !has_scheme(&uri) => {
                        format!("{}{uri}", String::from_utf8_lossy(&base))
                    }
                    _ => uri,
                }))
            }
            b"GoToR" | b"Launch" => {
                let file = action.get("F")?;
                let name = file
                    .get("UF")
                    .or_else(|| file.get("F"))
                    .unwrap_or(file)
                    .text()?;
                let page = action.get("D").and_then(|to| to.at(0)?.int());
                let page = page.map_or(String::new(), |page| format!("#page={}", page + 1));
                let scheme = if has_scheme(&name) { "" } else { "file:" };
                Some(LinkTarget::Uri(format!("{scheme}{name}{page}")))
            }
            b"Named" => {
                let last = self.pdf.page_count().checked_sub(1)?;
                let index = match action.get("N")?.name()?.as_slice() {
                    b"FirstPage" => 0,
                    b"LastPage" => last,
                    _ => return None,
                };
                Some(LinkTarget::Page { index, point: None })
            }
            _ => None,
        }
    }

    fn destination(&self, destination: &Object, depth: usize) -> Option<LinkTarget> {
        if depth > 8 {
            return None;
        }
        if !destination.is_array() {
            if let Some(inner) = destination.get("D") {
                return self.destination(&inner, depth + 1);
            }
            let name = destination.bytes().or_else(|| destination.name())?;
            return self.destination(&self.named(&name)?, depth + 1);
        }
        let page = destination.at(0)?;
        let index = match page.number() {
            Some(number) => *self.pages.get(&number)?,
            None => usize::try_from(page.int()?).ok()?,
        };
        let own = PageSpace::of(&self.pdf.page(index).ok()?);
        let number = |at: usize| destination.at(at)?.real();
        let kind = destination.at(1).and_then(|kind| kind.name());
        let point = match kind.as_deref() {
            Some(b"XYZ") => {
                let (left, top) = (number(2), number(3));
                let place = own.to_prev(left.unwrap_or(0.0), top.unwrap_or(0.0));
                // What the destination leaves open is the page's edge.
                let (x, y) = match own.turns() % 2 {
                    0 => (left, top),
                    _ => (top, left),
                };
                Some(Point::new(
                    x.map_or(0.0, |_| place.x),
                    y.map_or(0.0, |_| place.y),
                ))
            }
            Some(b"FitH" | b"FitBH") => {
                number(2).map(|top| Point::new(0.0, own.to_prev(0.0, top).y))
            }
            _ => None,
        };
        Some(LinkTarget::Page { index, point })
    }

    fn named(&self, name: &[u8]) -> Option<Object> {
        let catalog = self.pdf.catalog();
        if let Some(found) = catalog.get("Dests").and_then(|names| names.get(name)) {
            return Some(found);
        }
        let mut node = catalog.get("Names")?.get("Dests")?;
        'nodes: for _ in 0..DEPTH {
            if let Some(names) = node.get("Names") {
                return names
                    .items()
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .find(|pair| pair[0].bytes().as_deref() == Some(name))
                    .map(|pair| pair[1].clone());
            }
            for kid in node.get("Kids")?.items() {
                let limit = |at: usize| kid.get("Limits")?.at(at)?.bytes();
                let below = limit(0).is_some_and(|first| name < first.as_slice());
                let above = limit(1).is_some_and(|last| name > last.as_slice());
                if !below && !above {
                    node = kid;
                    continue 'nodes;
                }
            }
            return None;
        }
        None
    }
}

fn has_scheme(uri: &str) -> bool {
    uri.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte))
    })
}

impl Pdf {
    /// Such as "1.7".
    pub(super) fn version(&self) -> String {
        let head = &self.0.bytes[..self.0.bytes.len().min(1024)];
        let given = super::find(head, b"%PDF-").and_then(|at| {
            let digits = head.get(at + 5..at + 8)?;
            let text = std::str::from_utf8(digits).ok()?;
            text.parse::<f32>().ok().map(|_| text.to_owned())
        });
        let newer = self
            .catalog()
            .get("Version")
            .and_then(|version| version.text())
            .filter(|version| version.parse::<f32>().is_ok());
        let given = given.unwrap_or_else(|| "1.7".into());
        newer.filter(|newer| *newer > given).unwrap_or(given)
    }

    pub fn metadata(&self) -> Metadata {
        let info = self.trailer().get("Info");
        let read = |key: &str| {
            info.as_ref()
                .and_then(|info| info.get(key)?.text())
                .map(|text| text.trim().to_owned())
                .unwrap_or_default()
        };
        Metadata {
            title: read("Title"),
            author: read("Author"),
            subject: read("Subject"),
            keywords: read("Keywords"),
            creator: read("Creator"),
            producer: read("Producer"),
            created: read("CreationDate"),
            modified: read("ModDate"),
            format: format!("PDF {}", self.version()),
            encryption: match &*self.0.crypt.borrow() {
                Some(crypt) => crypt.description(),
                None => "None".into(),
            },
        }
    }

    pub fn outline(&self) -> Vec<OutlineItem> {
        let Some(root) = self.catalog().get("Outlines") else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        self.outline_items(&root, &Targets::new(self), &mut seen, 0)
    }

    fn outline_items(
        &self,
        parent: &Object,
        targets: &Targets,
        seen: &mut HashSet<i32>,
        depth: usize,
    ) -> Vec<OutlineItem> {
        let mut items = Vec::new();
        let mut next = parent.get("First").filter(|_| depth < DEPTH);
        while let Some(item) = next.filter(Object::is_dict) {
            let new = item.number().is_none_or(|number| seen.insert(number));
            if !new || seen.len() > MOST_ITEMS {
                break;
            }
            items.push(OutlineItem {
                title: item
                    .get("Title")
                    .and_then(|title| title.text())
                    .unwrap_or_default(),
                target: targets.of(&item),
                children: self.outline_items(&item, targets, seen, depth + 1),
            });
            next = item.get("Next");
        }
        items
    }

    /// The links on a page, in prev's coordinates.
    pub fn links(&self, page: &Object) -> Vec<Link> {
        let annotations = page.get("Annots").map(|list| list.items());
        let links: Vec<Object> = annotations
            .unwrap_or_default()
            .into_iter()
            .filter(|annotation| {
                annotation
                    .get("Subtype")
                    .and_then(|kind| kind.name())
                    .as_deref()
                    == Some(b"Link")
            })
            .collect();
        if links.is_empty() {
            return Vec::new();
        }
        let space = PageSpace::of(page);
        let targets = Targets::new(self);
        links
            .iter()
            .filter_map(|link| {
                Some(Link {
                    bounds: space.rect_to_prev(link.get("Rect")?.numbers()?),
                    target: targets.of(link)?,
                })
            })
            .collect()
    }
}
