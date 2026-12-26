//! A list with one entry to a dash: entries move, come and go, and the others stay as they are
//! written.
//!
//! Which comment goes with which entry:
//! - those on its lines, and those directly above it, with no empty line between;
//! - those below it that are indented further than its dash;
//! - those directly below it that an empty line keeps apart from the next entry.
//!
//! A comment with an empty line on both sides belongs to no entry and stays at its place, after as
//! many entries as before. What follows the last entry without being indented further isn't a part of
//! the list, so it stays at the end.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use serde_json::Value as Json;

use super::{Edits, Field, Part, Value, Writer, is_same};

/// An entry of a list with everything that goes with it.
#[derive(Clone)]
pub(super) struct Entry<'a> {
    part: &'a Part,
    /// Whole lines, from the comments above to those below.
    lines: Range<usize>,
    /// Where the dash is.
    column: usize,
    /// It has a comment below it that only an empty line keeps apart from the next one.
    below: bool,
}

impl<'a> Writer<'a> {
    /// The entries, if each begins with a dash on a line of its own.
    fn entries(&self, items: &'a [Part]) -> Option<Vec<Entry<'a>>> {
        let mut entries: Vec<Entry<'a>> = Vec::new();
        for part in items {
            if part.place.is_empty() {
                return None;
            }
            let dash = self.dash(part.place.start)?;
            let line = self.line_start(dash);
            let column = dash - line;
            if !self.text[line..dash].bytes().all(|byte| byte == b' ')
                || entries.first().is_some_and(|first| first.column != column)
            {
                return None;
            }
            let floor = entries.last().map_or(0, |upper| upper.lines.end);
            let mut start = line;
            while start > floor {
                let above = self.line_start(start - 1);
                if above < floor || !is_comment(&self.text[above..start]) {
                    break;
                }
                start = above;
            }
            if let Some(upper) = entries.last_mut()
                && upper.lines.end < start
            {
                // What is left between them begins with comments only if they are the upper one's.
                let mut end = upper.lines.end;
                while end < start && is_comment(&self.text[end..self.next_line(end)]) {
                    end = self.next_line(end);
                }
                upper.below = end > upper.lines.end;
                upper.lines.end = end;
            }
            let mut end = self.next_line(part.place.end);
            let mut at = end;
            while at < self.text.len() {
                let next = self.next_line(at);
                let found = &self.text[at..next];
                let indent = found.len() - found.trim_start_matches(' ').len();
                if is_comment(found) && indent > column {
                    end = next;
                } else if !found.trim().is_empty() {
                    break;
                }
                at = next;
            }
            entries.push(Entry {
                part,
                lines: start..end,
                column,
                below: false,
            });
        }
        (!entries.is_empty()).then_some(entries)
    }

    /// The dash in front of the value that begins here.
    fn dash(&self, value: usize) -> Option<usize> {
        let mut before = &self.text[..value];
        loop {
            before = before.trim_end_matches([' ', '\t']);
            if let Some(above) = before.strip_suffix('\n') {
                let line = &above[self.line_start(above.len())..];
                let comment = line
                    .char_indices()
                    .find(|&(at, c)| c == '#' && (at == 0 || line[..at].ends_with([' ', '\t'])));
                let cut = comment.map_or(0, |(at, _)| line.len() - at);
                before = above[..above.len() - cut].trim_end_matches('\r');
                continue;
            }
            let word = before.rfind([' ', '\t', '\n']).map_or(0, |at| at + 1);
            match &before[word..] {
                "-" => return Some(word),
                anchor if anchor.starts_with('&') => before = &before[..word],
                _ => return None,
            }
        }
    }

    /// The entries that have an `id` which is there once before and once after, so that it says the
    /// same one in whatever list it is.
    pub(super) fn movable(&self, root: &'a Part, wanted: &Json) -> HashMap<String, Entry<'a>> {
        let mut old = HashMap::new();
        self.find(root, &mut old);
        let mut new = HashMap::new();
        count(wanted, &mut new);
        let movable = old.into_iter().filter_map(|(id, entries)| {
            let [entry] = <[_; 1]>::try_from(entries).ok()?;
            let entry = entry.filter(|_| new.get(id) == Some(&1))?;
            Some((id.to_owned(), entry))
        });
        movable.collect()
    }

    /// Every `id` of an entry of a list, with where it is if that list has dashes.
    fn find(&self, part: &'a Part, found: &mut HashMap<&'a str, Vec<Option<Entry<'a>>>>) {
        match &part.value {
            Value::Text(_) => {}
            Value::Map(fields) => {
                for field in fields {
                    self.find(&field.value, found);
                }
            }
            Value::List(items) => {
                let mut entries = (!part.inline).then(|| self.entries(items)).flatten();
                for (at, item) in items.iter().enumerate() {
                    if let Some(id) = id_of(item) {
                        let entry = entries.as_mut().map(|entries| entries[at].clone());
                        found.entry(id).or_default().push(entry);
                    }
                    self.find(item, found);
                }
            }
        }
    }

    /// The entry of another list that this is, if it came from there.
    pub(super) fn moved(&self, wanted: &Json) -> Option<&Entry<'a>> {
        self.pool.get(wanted.get("id")?.as_str()?)
    }

    pub(super) fn change_list(
        &self,
        items: &'a [Part],
        wanted: &[Json],
        depth: usize,
        edits: &mut Edits,
    ) -> bool {
        let Some(old) = self.entries(items) else {
            return false;
        };
        let column = old[0].column;
        let matched = matched(&old, wanted);
        // What is between each entry and the one before.
        let between: Vec<&str> = old
            .windows(2)
            .map(|two| &self.text[two[0].lines.end..two[1].lines.start])
            .collect();
        let is_apart = between.iter().any(|gap| gap.starts_with('\n'));
        let mut result = String::new();
        let mut below = false;
        for (at, (new, found)) in wanted.iter().zip(matched).enumerate() {
            if at > 0 {
                let gap = match between.get(at - 1) {
                    Some(gap) => gap,
                    None if is_apart => "\n",
                    None => "",
                };
                // Or the comment below would be read as one above the next.
                if below && !gap.starts_with('\n') {
                    result.push('\n');
                }
                result += gap;
            }
            let found = found.map(|found| &old[found]);
            below = found.is_some_and(|entry| entry.below);
            result += &match found {
                Some(entry) => self.keep(entry, new, column, depth),
                None => self.list_entry(new, column, depth),
            };
        }
        // Comments that belong to no entry stay, also if there are fewer places now.
        for gap in between.iter().skip(wanted.len().saturating_sub(1)) {
            if gap.contains('#') {
                result += gap;
            }
        }
        let place = old[0].lines.start..old[old.len() - 1].lines.end;
        edits.push((place, result));
        true
    }

    /// A list that loses all its entries gets brackets behind its name.
    pub(super) fn empty_list(&self, field: &'a Field, new: &Json, edits: &mut Edits) -> bool {
        let (Value::List(items), Json::Array(new), false) =
            (&field.value.value, new, field.value.inline)
        else {
            return false;
        };
        let name = field.place.end;
        let Some(colon) = self.text[name..].find(':').map(|at| name + at + 1) else {
            return false;
        };
        if !new.is_empty() || !self.change_list(items, &[], 0, edits) {
            return false;
        }
        edits.push((colon..colon, " []".to_owned()));
        true
    }

    /// The lines of an entry that is written at this place for the first time.
    pub(super) fn list_entry(&self, value: &Json, column: usize, depth: usize) -> String {
        if let Some(entry) = self.moved(value) {
            return self.keep(entry, value, column, depth);
        }
        let item = self.item(value, column + 2, depth);
        format!("{}- {item}\n", " ".repeat(column))
    }

    /// The lines that an entry had, with what is different now, at this place.
    fn keep(&self, entry: &Entry<'a>, wanted: &Json, column: usize, depth: usize) -> String {
        let part = entry.part;
        let mut edits = Vec::new();
        if !is_same(part, wanted) && !self.change_value(part, wanted, depth, &mut edits) {
            let indent = self.column(part.place.start);
            let new = self.item(wanted, indent, depth);
            edits.push((part.place.clone(), new));
        }
        let lines = self.apply(entry.lines.clone(), edits);
        indented(&lines, entry.column, column)
    }
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

fn indented(lines: &str, from: usize, to: usize) -> String {
    if from == to {
        return lines.to_owned();
    }
    let (old, new) = (" ".repeat(from), " ".repeat(to));
    let lines = lines.split_inclusive('\n').map(|line| {
        if line.trim().is_empty() {
            line.to_owned()
        } else {
            // Only a comment can be further left than the dash.
            let rest = line.strip_prefix(&old);
            format!("{new}{}", rest.unwrap_or_else(|| line.trim_start()))
        }
    });
    lines.collect()
}

fn id_of(part: &Part) -> Option<&str> {
    let Value::Map(fields) = &part.value else {
        return None;
    };
    let id = fields.iter().find(|field| field.key == "id")?;
    match &id.value.value {
        Value::Text(id) => Some(id),
        _ => None,
    }
}

fn count<'a>(wanted: &'a Json, ids: &mut HashMap<&'a str, usize>) {
    match wanted {
        Json::Object(fields) => fields.values().for_each(|value| count(value, ids)),
        Json::Array(items) => {
            for item in items {
                if let Some(id) = item.get("id").and_then(Json::as_str) {
                    *ids.entry(id).or_default() += 1;
                }
                count(item, ids);
            }
        }
        _ => {}
    }
}

/// The `id`s of the entries of lists inside of this one, such as the panels of a column. What is
/// inside of an entry with an `id` belongs to that one.
fn inside<'a>(part: &'a Part, ids: &mut HashSet<&'a str>) {
    match &part.value {
        Value::Text(_) => {}
        Value::Map(fields) => fields.iter().for_each(|field| inside(&field.value, ids)),
        Value::List(items) => {
            for item in items {
                match id_of(item) {
                    Some(id) => {
                        ids.insert(id);
                    }
                    None => inside(item, ids),
                }
            }
        }
    }
}

fn inside_wanted<'a>(wanted: &'a Json, ids: &mut HashSet<&'a str>) {
    match wanted {
        Json::Object(fields) => fields.values().for_each(|value| inside_wanted(value, ids)),
        Json::Array(items) => {
            for item in items {
                match item.get("id").and_then(Json::as_str) {
                    Some(id) => {
                        ids.insert(id);
                    }
                    None => inside_wanted(item, ids),
                }
            }
        }
        _ => {}
    }
}

/// Which old entry each new one is: one that says the same, else one with its `id`, else the one that
/// has most of what is inside of it, such as a column with its panels. Entries that nothing tells
/// apart are taken by their place, and an emptied one by a field that it still has.
fn matched(old: &[Entry], wanted: &[Json]) -> Vec<Option<usize>> {
    let mut found = vec![None; wanted.len()];
    let mut free = vec![true; old.len()];
    let take = |new: usize, was: usize, found: &mut Vec<Option<usize>>, free: &mut Vec<bool>| {
        if found[new].is_none() && free[was] {
            found[new] = Some(was);
            free[was] = false;
        }
    };
    for (new, value) in wanted.iter().enumerate() {
        if let Some(was) = (0..old.len()).find(|&was| free[was] && is_same(old[was].part, value)) {
            take(new, was, &mut found, &mut free);
        }
    }
    let ids: Vec<_> = old.iter().map(|entry| id_of(entry.part)).collect();
    for (new, value) in wanted.iter().enumerate() {
        let id = value.get("id").and_then(Json::as_str);
        if let Some(was) = (0..old.len()).find(|&was| free[was] && id.is_some() && ids[was] == id) {
            take(new, was, &mut found, &mut free);
        }
    }
    let old_inside: Vec<HashSet<_>> = old
        .iter()
        .map(|entry| {
            let mut ids = HashSet::new();
            inside(entry.part, &mut ids);
            ids
        })
        .collect();
    let new_inside: Vec<HashSet<_>> = wanted
        .iter()
        .map(|value| {
            let mut ids = HashSet::new();
            inside_wanted(value, &mut ids);
            ids
        })
        .collect();
    let mut shares = Vec::new();
    for (new, inside) in new_inside.iter().enumerate() {
        for (was, other) in old_inside.iter().enumerate() {
            let shared = inside.intersection(other).count();
            if shared > 0 && ids[was].is_none() && wanted[new].get("id").is_none() {
                shares.push((shared, new, was));
            }
        }
    }
    shares.sort_by_key(|&(shared, new, was)| (std::cmp::Reverse(shared), new.abs_diff(was), new));
    for (_, new, was) in shares {
        take(new, was, &mut found, &mut free);
    }
    for (new, value) in wanted.iter().enumerate().take(old.len()) {
        let is_told_apart = value.get("id").is_some()
            || ids[new].is_some()
            || (!new_inside[new].is_empty() && !old_inside[new].is_empty());
        if !is_told_apart {
            take(new, new, &mut found, &mut free);
        }
    }
    // A column that lost all its panels still has its width.
    for (new, value) in wanted.iter().enumerate() {
        let is_emptied = |was: usize| {
            new_inside[new].is_empty() && ids[was].is_none() && has_a_field_of(old[was].part, value)
        };
        if value.get("id").is_none()
            && let Some(was) = (0..old.len()).find(|&was| free[was] && is_emptied(was))
        {
            take(new, was, &mut found, &mut free);
        }
    }
    found
}

fn has_a_field_of(part: &Part, wanted: &Json) -> bool {
    let Value::Map(fields) = &part.value else {
        return false;
    };
    fields.iter().any(|field| {
        let new = wanted.get(&field.key);
        new.is_some_and(|new| is_same(&field.value, new))
    })
}
