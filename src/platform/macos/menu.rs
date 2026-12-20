//! Status item, menu and timer. Sampling runs only between `menuWillOpen:` and `menuDidClose:`.
//! https://developer.apple.com/documentation/appkit/nsmenudelegate

use std::cell::Cell;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSFont, NSFontAttributeName,
    NSImage, NSMenu, NSMenuDelegate, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSAttributedString, NSDictionary, NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes,
    NSString, NSTimer, ns_string,
};

use super::open::open_target;
use super::os::is_macos_at_least;
use crate::config;
use crate::source::{Sampler, SysinfoSource};
use crate::stats::format::stats_from_sample;
use crate::stats::layout::{Entry, EntryKind, menu_entries};
use crate::stats::{Group, Sample, Stat, Target};

/// Delegate state. `Cell<Option<T>>` with take/set avoids shared ownership and interior borrows.
#[derive(Default)]
struct Ivars {
    sampler: Cell<Option<Sampler<SysinfoSource>>>,
    timer: Cell<Option<Retained<NSTimer>>>,
    menu: Cell<Option<Retained<NSMenu>>>,
    /// Held only to keep the menu bar item alive; dropping it removes the item.
    status_item: Cell<Option<Retained<NSStatusItem>>>,
    /// Kinds of the items currently in the menu, to tell if it can be updated in place.
    shape: Cell<Vec<EntryKind>>,
    /// Where each item of the menu leads when picked, indexed like the menu items.
    targets: Cell<Vec<Option<Target>>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `MenuController` does not implement Drop.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct MenuController;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for MenuController {}

    // SAFETY: `NSMenuDelegate` has no safety requirements; the signatures match the protocol.
    unsafe impl NSMenuDelegate for MenuController {
        #[unsafe(method(menuWillOpen:))]
        fn menu_will_open(&self, _menu: &NSMenu) {
            self.take_opening_sample();
            self.start_timer();
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, _menu: &NSMenu) {
            self.stop_timer();
        }
    }

    impl MenuController {
        // SAFETY: the signature matches the NSTimer target selector `-(void)refresh:(NSTimer *)`.
        #[unsafe(method(refresh:))]
        fn refresh(&self, _timer: &NSTimer) {
            self.take_refresh_sample();
        }

        // SAFETY: the signature matches a menu item action, `-(void)openRow:(id)sender`.
        #[unsafe(method(openRow:))]
        fn open_row(&self, sender: &NSMenuItem) {
            self.open_item_target(sender.tag());
        }
    }
);

impl MenuController {
    fn new(mtm: MainThreadMarker, sampler: Sampler<SysinfoSource>) -> Retained<Self> {
        let ivars = Ivars::default();
        ivars.sampler.set(Some(sampler));
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: the signature of `NSObject`'s `init` is correct.
        unsafe { msg_send![super(this), init] }
    }

    /// Opens where the picked row leads. The menu closes by itself, which stops the sampling.
    fn open_item_target(&self, index: isize) {
        let targets = self.ivars().targets.take();
        let target = usize::try_from(index)
            .ok()
            .and_then(|index| targets.get(index))
            .and_then(Option::as_ref);
        if let Some(target) = target {
            open_target(target);
        }
        self.ivars().targets.set(targets);
    }

    fn take_opening_sample(&self) {
        self.sample_and_show(|sampler| {
            sampler.open_with(config::OPENING_CPU_GAP, std::thread::sleep, Instant::now)
        });
    }

    fn take_refresh_sample(&self) {
        self.sample_and_show(|sampler| sampler.refresh_with(Instant::now));
    }

    /// Takes the sampler out of its cell, samples, puts it back and shows the rows.
    fn sample_and_show<F>(&self, sample: F)
    where
        F: FnOnce(&mut Sampler<SysinfoSource>) -> Sample,
    {
        let Some(mut sampler) = self.ivars().sampler.take() else {
            return;
        };
        let sample = sample(&mut sampler);
        self.ivars().sampler.set(Some(sampler));
        self.show(&stats_from_sample(&sample));
    }

    /// Shows the Stats grouped under headers, above the footer (separator and Quit item).
    /// While the shape of the menu is unchanged only the row texts are updated, so an open menu
    /// does not get rebuilt under the pointer and assistive technology keeps its place.
    fn show(&self, stats: &[Stat]) {
        let Some(menu) = self.ivars().menu.take() else {
            return;
        };
        let entries = menu_entries(stats);
        let shape: Vec<EntryKind> = entries.iter().map(Entry::kind).collect();
        self.ivars()
            .targets
            .set(entries.iter().map(entry_target).collect());
        if self.ivars().shape.take() == shape {
            update_rows(&menu, &entries);
        } else {
            self.rebuild(&menu, &entries);
        }
        self.ivars().shape.set(shape);
        self.ivars().menu.set(Some(menu));
    }

    fn rebuild(&self, menu: &NSMenu, entries: &[Entry]) {
        menu.removeAllItems();
        for (index, entry) in entries.iter().enumerate() {
            menu.addItem(&self.entry_item(index, entry));
        }
        if !entries.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
        }
        menu.addItem(&self.quit_item());
    }

    fn entry_item(&self, index: usize, entry: &Entry) -> Retained<NSMenuItem> {
        match entry {
            Entry::Header(group) => self.header_item(*group),
            Entry::Row(stat) => self.row_item(index, stat),
            Entry::Separator => NSMenuItem::separatorItem(self.mtm()),
        }
    }

    /// Native section header on macOS 14+, a bold disabled item before that.
    /// https://developer.apple.com/documentation/appkit/nsmenuitem/sectionheader(title:)
    fn header_item(&self, group: Group) -> Retained<NSMenuItem> {
        let title = NSString::from_str(group.title());
        if has_native_section_headers() {
            return NSMenuItem::sectionHeaderWithTitle(&title, self.mtm());
        }
        let item = self.plain_item(&title);
        // Not selectable, so it reads as a heading and not as a row.
        item.setEnabled(false);
        item.setAttributedTitle(Some(&bold_title(&title)));
        item
    }

    /// A row that opens its target when picked; `index` finds the target again from the item's tag.
    fn row_item(&self, index: usize, stat: &Stat) -> Retained<NSMenuItem> {
        let item = self.plain_item(&NSString::from_str(&row_title(stat)));
        item.setTag(index as isize);
        // SAFETY: `openRow:` is defined on this class with the menu item action signature.
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(sel!(openRow:)));
        }
        item.setAccessibilityLabel(Some(&NSString::from_str(&stat.accessibility_label)));
        item.setAccessibilityHelp(Some(&NSString::from_str(&stat.target.hint())));
        item
    }

    /// An enabled item: it keeps the normal text color (disabled items are dimmed and hard to read).
    fn plain_item(&self, title: &NSString) -> Retained<NSMenuItem> {
        // SAFETY: a nil action and an empty key equivalent are valid arguments.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm()),
                title,
                None,
                ns_string!(""),
            )
        }
    }

    fn quit_item(&self) -> Retained<NSMenuItem> {
        let title = NSString::from_str(&format!("Quit {}", config::APP_NAME));
        // SAFETY: `terminate:` is an NSApplication action; a nil target routes it through the responder chain.
        unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm()),
                &title,
                Some(sel!(terminate:)),
                ns_string!("q"),
            )
        }
    }

    /// The timer is added in the common modes so it also fires while the menu is tracking.
    /// https://developer.apple.com/documentation/foundation/nsrunloopcommonmodes
    fn start_timer(&self) {
        self.stop_timer();
        let target: &AnyObject = self;
        // SAFETY: `refresh:` is defined on this class with the NSTimer target signature.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                Duration::as_secs_f64(&config::REFRESH_INTERVAL),
                target,
                sel!(refresh:),
                None,
                true,
            )
        };
        // SAFETY: `NSRunLoopCommonModes` is a valid run loop mode constant.
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.ivars().timer.set(Some(timer));
    }

    fn stop_timer(&self) {
        if let Some(timer) = self.ivars().timer.take() {
            timer.invalidate();
        }
    }
}

/// Section headers (`NSMenuItem.sectionHeader(title:)`) exist from macOS 14.
fn has_native_section_headers() -> bool {
    is_macos_at_least(SECTION_HEADERS_MACOS_MAJOR)
}

const SECTION_HEADERS_MACOS_MAJOR: isize = 14;

fn bold_title(title: &NSString) -> Retained<NSAttributedString> {
    let font = NSFont::boldSystemFontOfSize(NSFont::systemFontSize());
    // SAFETY: `NSFontAttributeName` is a valid attribute key and its value is an NSFont.
    unsafe {
        let attributes = NSDictionary::from_slices(&[NSFontAttributeName], &[&*font as &AnyObject]);
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            title,
            Some(&attributes),
        )
    }
}

fn entry_target(entry: &Entry) -> Option<Target> {
    match entry {
        Entry::Row(stat) => Some(stat.target.clone()),
        Entry::Header(_) | Entry::Separator => None,
    }
}

fn row_title(stat: &Stat) -> String {
    format!("{}: {}", stat.label, stat.value)
}

/// VoiceOver reads the explicit accessibility label, which spells out the missing marker.
fn update_rows(menu: &NSMenu, entries: &[Entry]) {
    for (index, entry) in entries.iter().enumerate() {
        let Entry::Row(stat) = entry else {
            continue;
        };
        let Some(item) = menu.itemAtIndex(index as isize) else {
            continue;
        };
        item.setTitle(&NSString::from_str(&row_title(stat)));
        item.setAccessibilityLabel(Some(&NSString::from_str(&stat.accessibility_label)));
        item.setAccessibilityHelp(Some(&NSString::from_str(&stat.target.hint())));
    }
}

/// Shows the status item and runs the application until it is quit.
pub fn run_menu_bar() -> ExitCode {
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!(
            "{}: the menu bar must be driven from the main thread",
            config::APP_NAME
        );
        return ExitCode::FAILURE;
    };
    let sampler = match SysinfoSource::new() {
        Ok(source) => Sampler::new(source),
        Err(error) => {
            eprintln!(
                "{}: cannot read system information: {error}",
                config::APP_NAME
            );
            return ExitCode::FAILURE;
        }
    };

    let app = NSApplication::sharedApplication(mtm);
    // Accessory: no Dock icon, even when run unbundled.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let controller = MenuController::new(mtm, sampler);
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    menu.setAutoenablesItems(false);

    let status_item =
        NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    show_menu_bar_icon(&status_item, mtm);
    status_item.setMenu(Some(&menu));

    controller.ivars().menu.set(Some(menu));
    controller.ivars().status_item.set(Some(status_item));
    // The menu is empty until it first opens; the Quit item must exist before then.
    controller.show(&[]);

    app.run();
    ExitCode::SUCCESS
}

/// Template SF Symbol (follows light/dark); falls back to a text title when it is unavailable.
/// https://developer.apple.com/documentation/appkit/nsimage/init(systemsymbolname:accessibilitydescription:)
fn show_menu_bar_icon(status_item: &NSStatusItem, mtm: MainThreadMarker) {
    let Some(button) = status_item.button(mtm) else {
        return;
    };
    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(config::SF_SYMBOL_NAME),
        Some(&NSString::from_str(config::ACCESSIBILITY_DESCRIPTION)),
    );
    match symbol {
        Some(image) => {
            image.setTemplate(true);
            button.setImage(Some(&image));
        }
        None => button.setTitle(&NSString::from_str(config::FALLBACK_TITLE)),
    }
    button.setAccessibilityLabel(Some(&NSString::from_str(config::ACCESSIBILITY_DESCRIPTION)));
}
