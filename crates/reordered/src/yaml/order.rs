//! Deciding the order of each collection's entries.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use yaml_edit::SyntaxKind;

use super::{SyntaxNode, entries, is_collection, scalar};
use crate::path::PathSegment;
use crate::value::Value;
use crate::{Error, Sorter};

/// The entries of each collection that moves, as positions in written order.
pub(super) type Orders = HashMap<SyntaxNode, Vec<usize>>;

/// How many nodes aliases may repeat, so that nested aliases cannot expand without limit.
const MAX_ALIASED_NODES: usize = 100_000;

pub(super) fn orders(sorter: &Sorter, root: &SyntaxNode) -> Result<Orders, Error> {
    let mut orders = Orders::new();
    for document in root.children() {
        let anchors = Anchors::read(&document)?;
        let mut walk = Walk {
            anchors: &anchors,
            orders: &mut orders,
            sorter,
        };
        if let Some(content) = content(&document) {
            walk.sort(&content, &mut Vec::new())?;
        }
    }
    Ok(orders)
}

struct Walk<'a> {
    anchors: &'a Anchors,
    orders: &'a mut Orders,
    sorter: &'a Sorter,
}

impl Walk<'_> {
    /// Order a collection after everything inside it, since arrays compare by sorted contents.
    fn sort(&mut self, node: &SyntaxNode, path: &mut Vec<PathSegment>) -> Result<(), Error> {
        if !is_collection(node) {
            return Ok(());
        }
        let entries: Vec<SyntaxNode> = entries(node).collect();
        let wanted = if node.kind() == SyntaxKind::MAPPING {
            let keys = self.keys(&entries)?;
            for (entry, key) in entries.iter().zip(&keys) {
                path.push(key.segment());
                self.sort_child(entry, SyntaxKind::VALUE, path)?;
                path.pop();
            }
            let names: Vec<String> = keys.iter().map(Key::name).collect();
            self.sorter.object_order(path, &names)
        } else {
            for (index, entry) in entries.iter().enumerate() {
                path.push(PathSegment::Index(index));
                if let Some(content) = content(entry) {
                    self.sort(&content, path)?;
                }
                path.pop();
            }
            let mut failure = None;
            let wanted = self.sorter.array_order(path, entries.len(), || {
                let mut reader = Reader::new(self.anchors, self.orders);
                let values: Result<Vec<Value>, Error> =
                    entries.iter().map(|entry| reader.value(entry)).collect();
                values.unwrap_or_else(|error| {
                    failure = Some(error);
                    Vec::new()
                })
            });
            if let Some(error) = failure {
                return Err(error);
            }
            wanted
        };
        if let Some(wanted) = wanted {
            let order = self.anchors.constrain(node, wanted);
            if !order.is_sorted() {
                self.orders.insert(node.clone(), order);
            }
        }
        Ok(())
    }

    fn sort_child(
        &mut self,
        entry: &SyntaxNode,
        part: SyntaxKind,
        path: &mut Vec<PathSegment>,
    ) -> Result<(), Error> {
        let value = entry.children().find(|child| child.kind() == part);
        match value.as_ref().and_then(content) {
            Some(content) => self.sort(&content, path),
            None => Ok(()),
        }
    }

    fn keys(&self, entries: &[SyntaxNode]) -> Result<Vec<Key>, Error> {
        let mut reader = Reader::new(self.anchors, self.orders);
        let mut seen = HashSet::new();
        let mut keys = Vec::with_capacity(entries.len());
        for entry in entries {
            let key = entry
                .children()
                .find(|child| child.kind() == SyntaxKind::KEY);
            let key = match key {
                Some(key) => Key(reader.value(&key)?),
                None => Key(Value::Null),
            };
            // JSON text tells `1` from `"1"`, which are different keys.
            if !seen.insert(key.0.to_json(true)) {
                return Err(Error::Parse(format!("duplicate key `{}`", key.name())));
            }
            keys.push(key);
        }
        Ok(keys)
    }
}

struct Key(Value);

impl Key {
    fn name(&self) -> String {
        match &self.0 {
            Value::String(text) => text.clone(),
            value => value.to_json(false),
        }
    }

    /// A whole number selects the same path patterns as an array index.
    fn segment(&self) -> PathSegment {
        match &self.0 {
            Value::Number(number) => match self.name().parse() {
                Ok(index) if *number >= 0.0 => PathSegment::Index(index),
                _ => PathSegment::Key(self.name()),
            },
            _ => PathSegment::Key(self.name()),
        }
    }
}

/// The node a key, value, sequence entry, tag or document holds.
fn content(container: &SyntaxNode) -> Option<SyntaxNode> {
    let child = container.children().find(|child| {
        is_collection(child)
            || matches!(
                child.kind(),
                SyntaxKind::ALIAS | SyntaxKind::SCALAR | SyntaxKind::TAGGED_NODE
            )
    })?;
    match child.kind() {
        SyntaxKind::TAGGED_NODE => content(&child),
        _ => Some(child),
    }
}

fn tag(content: &SyntaxNode) -> Option<String> {
    let parent = content.parent()?;
    let tag = parent
        .children_with_tokens()
        .filter_map(|child| child.into_token())
        .find(|token| token.kind() == SyntaxKind::TAG)?;
    Some(tag.text().to_owned())
}

/// Reads nodes as values, following aliases.
struct Reader<'a> {
    aliased: usize,
    anchors: &'a Anchors,
    /// Nodes being read, to notice an alias to something that contains it.
    open: Vec<SyntaxNode>,
    orders: &'a Orders,
    within_alias: usize,
}

impl<'a> Reader<'a> {
    fn new(anchors: &'a Anchors, orders: &'a Orders) -> Self {
        Self {
            aliased: 0,
            anchors,
            open: Vec::new(),
            orders,
            within_alias: 0,
        }
    }

    fn value(&mut self, container: &SyntaxNode) -> Result<Value, Error> {
        match content(container) {
            Some(node) => self.read(&node),
            None => Ok(Value::Null),
        }
    }

    fn read(&mut self, node: &SyntaxNode) -> Result<Value, Error> {
        if self.within_alias > 0 {
            self.aliased += 1;
            if self.aliased > MAX_ALIASED_NODES {
                return Err(Error::Parse("aliases expand to too many values".to_owned()));
            }
        }
        match node.kind() {
            SyntaxKind::SCALAR => return Ok(scalar::value(node, tag(node).as_deref())),
            SyntaxKind::ALIAS => {
                let Some(target) = self.anchors.targets.get(node) else {
                    return Ok(Value::Null);
                };
                if self.open.contains(target) {
                    return Ok(Value::String("[Circular]".to_owned()));
                }
                self.within_alias += 1;
                let value = self.read(target);
                self.within_alias -= 1;
                return value;
            }
            _ => {}
        }
        self.open.push(node.clone());
        let entries: Vec<SyntaxNode> = entries(node).collect();
        let written: Vec<usize>;
        let order = match self.orders.get(node) {
            Some(order) => order,
            None => {
                written = (0..entries.len()).collect();
                &written
            }
        };
        let sorted = order.iter().map(|&index| &entries[index]);
        let value = if node.kind() == SyntaxKind::MAPPING {
            let mut object = Vec::with_capacity(entries.len());
            for entry in sorted {
                let mut part = |kind| match entry.children().find(|child| child.kind() == kind) {
                    Some(part) => self.value(&part),
                    None => Ok(Value::Null),
                };
                let key = match part(SyntaxKind::KEY)? {
                    // JavaScript objects name a null key with an empty string.
                    Value::Null => String::new(),
                    key => Key(key).name(),
                };
                object.push((key, part(SyntaxKind::VALUE)?));
            }
            Value::Object(object)
        } else {
            let values: Result<_, _> = sorted.map(|entry| self.value(entry)).collect();
            Value::Array(values?)
        };
        self.open.pop();
        Ok(value)
    }
}

/// A document's anchors, and which entries they force to stay in order.
struct Anchors {
    /// For each collection, pairs of entries where the first must stay before the second.
    constraints: HashMap<SyntaxNode, HashSet<(usize, usize)>>,
    /// The node each alias refers to.
    targets: HashMap<SyntaxNode, SyntaxNode>,
}

/// The collections and entry positions leading to an anchor or alias.
type Place = Vec<(SyntaxNode, usize)>;

/// An anchor name's latest declaration.
struct Declaration {
    aliases: Vec<Place>,
    place: Place,
    target: Option<SyntaxNode>,
}

impl Anchors {
    fn read(document: &SyntaxNode) -> Result<Self, Error> {
        let mut anchors = Self {
            constraints: HashMap::new(),
            targets: HashMap::new(),
        };
        anchors.walk(document, &mut Vec::new(), &mut HashMap::new())?;
        Ok(anchors)
    }

    fn walk(
        &mut self,
        node: &SyntaxNode,
        place: &mut Place,
        declared: &mut HashMap<String, Declaration>,
    ) -> Result<(), Error> {
        let mut position = 0;
        for child in node.children_with_tokens() {
            match child {
                rowan::NodeOrToken::Token(token) if token.kind() == SyntaxKind::ANCHOR => {
                    let name = token.text().trim_start_matches('&').to_owned();
                    if let Some(previous) = declared.get(&name) {
                        // Moving anything bound to the previous declaration past this one would
                        // bind it to this one instead.
                        self.keep_before(&previous.place, place);
                        for alias in &previous.aliases {
                            self.keep_before(alias, place);
                        }
                    }
                    let declaration = Declaration {
                        aliases: Vec::new(),
                        place: place.clone(),
                        target: content(node),
                    };
                    declared.insert(name, declaration);
                }
                rowan::NodeOrToken::Token(_) => {}
                rowan::NodeOrToken::Node(child) if child.kind() == SyntaxKind::ALIAS => {
                    let text = child.text().to_string();
                    let name = text.trim().trim_start_matches('*');
                    let Some(declaration) = declared.get_mut(name) else {
                        return Err(Error::Parse(format!("unknown anchor `{name}`")));
                    };
                    declaration.aliases.push(place.clone());
                    if let Some(target) = &declaration.target {
                        self.targets.insert(child, target.clone());
                    }
                    let declared_at = declaration.place.clone();
                    self.keep_before(&declared_at, place);
                }
                rowan::NodeOrToken::Node(child) => {
                    let is_entry = is_collection(node);
                    if is_entry {
                        place.push((node.clone(), position));
                        position += 1;
                    }
                    self.walk(&child, place, declared)?;
                    if is_entry {
                        place.pop();
                    }
                }
            }
        }
        Ok(())
    }

    /// Keep two places in order, where their paths through the document part.
    fn keep_before(&mut self, before: &Place, after: &Place) {
        let parting = before.iter().zip(after).find(|(a, b)| a != b);
        if let Some(((collection, before), (other, after))) = parting
            && collection == other
        {
            let pairs = self.constraints.entry(collection.clone()).or_default();
            pairs.insert((*before, *after));
        }
    }

    /// The closest order to `wanted` that keeps anchors where their aliases can use them: always
    /// the earliest wanted entry that nothing left over must precede.
    fn constrain(&self, collection: &SyntaxNode, wanted: Vec<usize>) -> Vec<usize> {
        let Some(pairs) = self.constraints.get(collection) else {
            return wanted;
        };
        let mut ranks = vec![0; wanted.len()];
        for (rank, &entry) in wanted.iter().enumerate() {
            ranks[entry] = rank;
        }
        let mut waiting_on = vec![0; wanted.len()];
        let mut followers = vec![Vec::new(); wanted.len()];
        for &(before, after) in pairs {
            waiting_on[after] += 1;
            followers[before].push(after);
        }
        let mut ready: BinaryHeap<Reverse<usize>> = (0..wanted.len())
            .filter(|&entry| waiting_on[entry] == 0)
            .map(|entry| Reverse(ranks[entry]))
            .collect();
        let mut order = Vec::with_capacity(wanted.len());
        while let Some(Reverse(rank)) = ready.pop() {
            let entry = wanted[rank];
            order.push(entry);
            for &follower in &followers[entry] {
                waiting_on[follower] -= 1;
                if waiting_on[follower] == 0 {
                    ready.push(Reverse(ranks[follower]));
                }
            }
        }
        // Every pair follows written order, so no entries can wait on each other.
        debug_assert_eq!(order.len(), wanted.len());
        order
    }
}
