//! Pure menu layout: where headers and separators go between the Stat rows.

use super::{Group, Stat};

/// One item of the menu above its footer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Header(Group),
    Row(Stat),
    Separator,
}

/// What kind of item an [`Entry`] is. Equal kinds mean the menu can be updated in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Header,
    Row,
    Separator,
}

impl Entry {
    pub fn kind(&self) -> EntryKind {
        match self {
            Entry::Header(_) => EntryKind::Header,
            Entry::Row(_) => EntryKind::Row,
            Entry::Separator => EntryKind::Separator,
        }
    }
}

/// A header before the first row of each group and a separator between groups.
pub fn menu_entries(stats: &[Stat]) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut current_group: Option<Group> = None;
    for stat in stats {
        if current_group != Some(stat.group) {
            if current_group.is_some() {
                entries.push(Entry::Separator);
            }
            entries.push(Entry::Header(stat.group));
            current_group = Some(stat.group);
        }
        entries.push(Entry::Row(stat.clone()));
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Target;

    fn stat(group: Group, label: &str) -> Stat {
        Stat {
            target: Target::ProcessMonitor,
            group,
            label: label.into(),
            value: "1".into(),
            accessibility_label: label.into(),
        }
    }

    fn kinds(entries: &[Entry]) -> Vec<EntryKind> {
        entries.iter().map(Entry::kind).collect()
    }

    #[test]
    fn menu_entries_puts_a_header_before_each_group_and_a_separator_between() {
        // Arrange
        let stats = [
            stat(Group::Cpu, "a"),
            stat(Group::Cpu, "b"),
            stat(Group::Memory, "c"),
            stat(Group::Power, "d"),
        ];
        // Act
        let entries = menu_entries(&stats);
        // Assert
        use EntryKind::{Header, Row, Separator};
        assert_eq!(
            kinds(&entries),
            [
                Header, Row, Row, Separator, Header, Row, Separator, Header, Row
            ]
        );
        assert_eq!(entries[0], Entry::Header(Group::Cpu));
        assert_eq!(entries[4], Entry::Header(Group::Memory));
        assert_eq!(entries[7], Entry::Header(Group::Power));
    }

    #[test]
    fn menu_entries_of_nothing_is_empty() {
        assert!(menu_entries(&[]).is_empty());
    }

    #[test]
    fn menu_entries_keeps_every_row_in_order() {
        let stats = [stat(Group::Disk, "x"), stat(Group::Disk, "y")];
        let rows: Vec<String> = menu_entries(&stats)
            .into_iter()
            .filter_map(|entry| match entry {
                Entry::Row(stat) => Some(stat.label),
                _ => None,
            })
            .collect();
        assert_eq!(rows, ["x", "y"]);
    }
}
