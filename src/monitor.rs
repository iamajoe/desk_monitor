//! The portable heart of the app: what the menu shows and when, as a state machine.
//!
//! A platform only forwards what happens to it as an [`Event`] and performs the [`Command`]s that
//! come back (draw this menu, start the timer, open this). All state and every decision live
//! here, so a new platform never re-implements any of it.

use std::time::{Duration, Instant};

use crate::config;
use crate::source::{Sampler, StatsSource};
use crate::stats::Target;
use crate::stats::format::stats_from_sample;
use crate::stats::layout::{Entry, EntryKind, menu_entries};

/// Something that happened, reported by the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The menu bar item exists and the menu can be given its first content.
    Started,
    MenuOpened,
    MenuClosed,
    /// The refresh timer fired.
    Tick,
    /// The item at this index of the last rendered menu was picked.
    RowPicked(usize),
}

/// Something the platform must perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Render(Render),
    /// Fire [`Event::Tick`] repeatedly at this interval until stopped.
    StartTimer(Duration),
    StopTimer,
    Open(Target),
}

/// How to bring the menu up to date. Indexes of the entries are the ones in [`Event::RowPicked`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Render {
    /// The shape changed: replace all items.
    Rebuild(Vec<Entry>),
    /// Same shape as before: only the row texts changed, so items can be updated in place.
    UpdateRows(Vec<Entry>),
}

/// Menu state: samples only while the menu is open (ADR 0004).
#[derive(Debug)]
pub struct Monitor<S: StatsSource> {
    sampler: Sampler<S>,
    opening_gap: Duration,
    is_open: bool,
    /// Kinds of the items last rendered; `None` until the first render.
    shape: Option<Vec<EntryKind>>,
    targets: Vec<Option<Target>>,
}

impl<S: StatsSource> Monitor<S> {
    pub fn new(source: S) -> Self {
        Self::with_opening_gap(source, config::OPENING_CPU_GAP)
    }

    /// Like [`Monitor::new`] with a chosen gap between the two CPU measurements of the opening sample.
    fn with_opening_gap(source: S, opening_gap: Duration) -> Self {
        Self {
            sampler: Sampler::new(source),
            opening_gap,
            is_open: false,
            shape: None,
            targets: Vec::new(),
        }
    }

    /// Advances the state and says what the platform must do. Dropping the commands would lose
    /// actions, hence `must_use`.
    #[must_use]
    pub fn handle(&mut self, event: Event) -> Vec<Command> {
        match event {
            Event::Started => vec![self.render(Vec::new())],
            Event::MenuOpened => self.open(),
            Event::MenuClosed => self.close(),
            Event::Tick => self.refresh(),
            Event::RowPicked(index) => self.open_row(index),
        }
    }

    /// Opening sample, then the periodic refresh until the menu closes.
    fn open(&mut self) -> Vec<Command> {
        self.is_open = true;
        let sample = self
            .sampler
            .open_with(self.opening_gap, std::thread::sleep, Instant::now);
        vec![
            self.render(menu_entries(&stats_from_sample(&sample))),
            Command::StartTimer(config::REFRESH_INTERVAL),
        ]
    }

    fn close(&mut self) -> Vec<Command> {
        self.is_open = false;
        vec![Command::StopTimer]
    }

    /// Nothing is sampled while the menu is closed, even if a stray tick arrives (ADR 0004).
    fn refresh(&mut self) -> Vec<Command> {
        if !self.is_open {
            return Vec::new();
        }
        let sample = self.sampler.refresh_with(Instant::now);
        vec![self.render(menu_entries(&stats_from_sample(&sample)))]
    }

    fn open_row(&self, index: usize) -> Vec<Command> {
        match self.targets.get(index) {
            Some(Some(target)) => vec![Command::Open(target.clone())],
            _ => Vec::new(),
        }
    }

    /// Remembers what the menu now holds and picks the cheapest way to show it: items are only
    /// updated in place while the shape is unchanged, so an open menu is not rebuilt under the
    /// pointer and assistive technology keeps its place.
    fn render(&mut self, entries: Vec<Entry>) -> Command {
        let shape: Vec<EntryKind> = entries.iter().map(Entry::kind).collect();
        self.targets = entries.iter().map(target_of).collect();
        let is_same_shape = self.shape.as_ref() == Some(&shape);
        self.shape = Some(shape);
        if is_same_shape {
            return Command::Render(Render::UpdateRows(entries));
        }
        Command::Render(Render::Rebuild(entries))
    }
}

fn target_of(entry: &Entry) -> Option<Target> {
    match entry {
        Entry::Row(stat) => Some(stat.target.clone()),
        Entry::Header(_) | Entry::Separator => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::fake::FakeSource;
    use crate::stats::{Group, Volume};

    impl Monitor<FakeSource> {
        fn sampler_source_refreshes(&self) -> usize {
            self.sampler.source().refreshes
        }

        fn sampler_source_mut(&mut self) -> &mut FakeSource {
            self.sampler.source_mut()
        }
    }

    fn monitor_with(source: FakeSource) -> Monitor<FakeSource> {
        Monitor::with_opening_gap(source, Duration::ZERO)
    }

    fn rendered(commands: &[Command]) -> Option<&Render> {
        commands.iter().find_map(|command| match command {
            Command::Render(render) => Some(render),
            _ => None,
        })
    }

    fn entries(render: &Render) -> &[Entry] {
        match render {
            Render::Rebuild(entries) | Render::UpdateRows(entries) => entries,
        }
    }

    fn backup_volume() -> Volume {
        Volume {
            name: "Backup".into(),
            mount_point: "/Volumes/Backup".into(),
            used_bytes: 1,
            total_bytes: 2,
        }
    }

    #[test]
    fn started_renders_an_empty_menu() {
        // Arrange
        let mut monitor = monitor_with(FakeSource::default());
        // Act
        let commands = monitor.handle(Event::Started);
        // Assert
        assert_eq!(commands, vec![Command::Render(Render::Rebuild(Vec::new()))]);
    }

    #[test]
    fn opening_renders_a_sample_and_starts_the_timer() {
        // Arrange
        let source = FakeSource {
            cpu: vec![50.0, 100.0],
            ..FakeSource::default()
        };
        let mut monitor = monitor_with(source);
        let _ = monitor.handle(Event::Started);
        // Act
        let commands = monitor.handle(Event::MenuOpened);
        // Assert
        let render = rendered(&commands).expect("a render command");
        assert!(matches!(render, Render::Rebuild(entries) if !entries.is_empty()));
        assert!(commands.contains(&Command::StartTimer(config::REFRESH_INTERVAL)));
    }

    #[test]
    fn opening_measures_cpu_twice_and_a_tick_once() {
        // Arrange
        let mut monitor = monitor_with(FakeSource::default());
        // Act
        let _ = monitor.handle(Event::MenuOpened);
        let after_opening = monitor.sampler_source_refreshes();
        let _ = monitor.handle(Event::Tick);
        // Assert
        assert_eq!(after_opening, 2);
        assert_eq!(monitor.sampler_source_refreshes(), 3);
    }

    #[test]
    fn tick_while_open_updates_rows_in_place_when_the_shape_is_unchanged() {
        // Arrange
        let mut monitor = monitor_with(FakeSource::default());
        let _ = monitor.handle(Event::MenuOpened);
        // Act
        let commands = monitor.handle(Event::Tick);
        // Assert
        assert!(matches!(rendered(&commands), Some(Render::UpdateRows(_))));
    }

    #[test]
    fn tick_rebuilds_when_the_shape_changes() {
        // Arrange: the menu opened without volumes, then one appears.
        let mut monitor = monitor_with(FakeSource::default());
        let _ = monitor.handle(Event::MenuOpened);
        monitor.sampler_source_mut().volumes = vec![backup_volume()];
        // Act
        let commands = monitor.handle(Event::Tick);
        // Assert
        assert!(matches!(rendered(&commands), Some(Render::Rebuild(_))));
    }

    #[test]
    fn tick_while_closed_does_nothing() {
        // Arrange
        let mut monitor = monitor_with(FakeSource::default());
        let _ = monitor.handle(Event::MenuOpened);
        let _ = monitor.handle(Event::MenuClosed);
        let refreshes = monitor.sampler_source_refreshes();
        // Act
        let commands = monitor.handle(Event::Tick);
        // Assert
        assert!(commands.is_empty());
        assert_eq!(monitor.sampler_source_refreshes(), refreshes);
    }

    #[test]
    fn closing_stops_the_timer() {
        // Arrange
        let mut monitor = monitor_with(FakeSource::default());
        let _ = monitor.handle(Event::MenuOpened);
        // Act
        let commands = monitor.handle(Event::MenuClosed);
        // Assert
        assert_eq!(commands, vec![Command::StopTimer]);
    }

    #[test]
    fn picking_a_row_opens_its_target() {
        // Arrange
        let source = FakeSource {
            volumes: vec![backup_volume()],
            ..FakeSource::default()
        };
        let mut monitor = monitor_with(source);
        let commands = monitor.handle(Event::MenuOpened);
        let render = rendered(&commands).expect("a render command");
        let table: Vec<(usize, Target)> = entries(render)
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| match entry {
                Entry::Row(stat) => Some((index, stat.target.clone())),
                _ => None,
            })
            .collect();
        assert!(!table.is_empty());
        for (index, target) in table {
            // Act
            let commands = monitor.handle(Event::RowPicked(index));
            // Assert
            assert_eq!(commands, vec![Command::Open(target)], "index {index}");
        }
    }

    #[test]
    fn picking_a_header_a_separator_or_nothing_does_nothing() {
        // Arrange
        let source = FakeSource {
            volumes: vec![backup_volume()],
            ..FakeSource::default()
        };
        let mut monitor = monitor_with(source);
        let commands = monitor.handle(Event::MenuOpened);
        let render = rendered(&commands).expect("a render command");
        let non_rows: Vec<usize> = entries(render)
            .iter()
            .enumerate()
            .filter(|(_, entry)| !matches!(entry, Entry::Row(_)))
            .map(|(index, _)| index)
            .collect();
        assert!(!non_rows.is_empty());
        for index in non_rows.into_iter().chain([usize::MAX]) {
            // Act
            let commands = monitor.handle(Event::RowPicked(index));
            // Assert
            assert!(commands.is_empty(), "index {index}");
        }
    }

    #[test]
    fn rows_carry_their_group_headers() {
        // Arrange
        let mut monitor = monitor_with(FakeSource::default());
        // Act
        let commands = monitor.handle(Event::MenuOpened);
        // Assert
        let render = rendered(&commands).expect("a render command");
        assert_eq!(entries(render)[0], Entry::Header(Group::Cpu));
    }
}
