//! The macOS menu bar shell. It holds no logic: it forwards what happens to the portable
//! [`Monitor`] as events and performs the commands that come back with AppKit.
//! <https://developer.apple.com/documentation/appkit/nsmenudelegate>

use std::cell::Cell;
use std::process::ExitCode;
use std::time::Duration;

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
use super::source::MacosSource;
use crate::config;
use crate::monitor::{Command, Event, Monitor, Render};
use crate::stats::Group;
use crate::stats::Stat;
use crate::stats::layout::Entry;

const SECTION_HEADERS_MACOS_MAJOR: isize = 14;

/// Delegate state: the portable monitor and the AppKit objects that must stay alive.
/// `Cell<Option<T>>` with take/set avoids shared ownership and interior borrows.
#[derive(Default)]
struct Ivars {
    monitor: Cell<Option<Monitor<MacosSource>>>,
    timer: Cell<Option<Retained<NSTimer>>>,
    menu: Cell<Option<Retained<NSMenu>>>,
    /// Held only to keep the menu bar item alive; dropping it removes the item.
    status_item: Cell<Option<Retained<NSStatusItem>>>,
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
            self.dispatch(Event::MenuOpened);
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, _menu: &NSMenu) {
            self.dispatch(Event::MenuClosed);
        }
    }

    impl MenuController {
        // SAFETY: the signature matches the NSTimer target selector `-(void)refresh:(NSTimer *)`.
        #[unsafe(method(refresh:))]
        fn refresh(&self, _timer: &NSTimer) {
            self.dispatch(Event::Tick);
        }

        // SAFETY: the signature matches a menu item action, `-(void)openRow:(id)sender`.
        #[unsafe(method(openRow:))]
        fn open_row(&self, sender: &NSMenuItem) {
            if let Ok(index) = usize::try_from(sender.tag()) {
                self.dispatch(Event::RowPicked(index));
            }
        }
    }
);

impl MenuController {
    fn new(mtm: MainThreadMarker, monitor: Monitor<MacosSource>) -> Retained<Self> {
        let ivars = Ivars::default();
        ivars.monitor.set(Some(monitor));
        let this = Self::alloc(mtm).set_ivars(ivars);
        // SAFETY: the signature of `NSObject`'s `init` is correct.
        unsafe { msg_send![super(this), init] }
    }

    /// Reports an event to the monitor, then performs what it asks for. The monitor is put back
    /// before performing, so a command that triggers another event finds it.
    fn dispatch(&self, event: Event) {
        let Some(mut monitor) = self.ivars().monitor.take() else {
            return;
        };
        let commands = monitor.handle(event);
        self.ivars().monitor.set(Some(monitor));
        for command in commands {
            self.perform(command);
        }
    }

    fn perform(&self, command: Command) {
        match command {
            Command::Render(render) => self.render(&render),
            Command::StartTimer(interval) => self.start_timer(interval),
            Command::StopTimer => self.stop_timer(),
            Command::Open(target) => open_target(&target),
        }
    }

    fn render(&self, render: &Render) {
        let Some(menu) = self.ivars().menu.take() else {
            return;
        };
        match render {
            Render::Rebuild(entries) => self.rebuild(&menu, entries),
            Render::UpdateRows(entries) => update_rows(&menu, entries),
        }
        self.ivars().menu.set(Some(menu));
    }

    /// Items are tagged with their entry index, which is what [`Event::RowPicked`] carries.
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
    /// <https://developer.apple.com/documentation/appkit/nsmenuitem/sectionheader(title:)>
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

    fn row_item(&self, index: usize, stat: &Stat) -> Retained<NSMenuItem> {
        let item = self.plain_item(&NSString::from_str(&stat.title()));
        // A tag that does not fit is left at 0, which is never a row (index 0 is a header).
        item.setTag(isize::try_from(index).unwrap_or_default());
        // SAFETY: `openRow:` is defined on this class with the menu item action signature.
        unsafe {
            item.setTarget(Some(self));
            item.setAction(Some(sel!(openRow:)));
        }
        describe_row(&item, stat);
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
    /// <https://developer.apple.com/documentation/foundation/nsrunloopcommonmodes>
    fn start_timer(&self, interval: Duration) {
        self.stop_timer();
        let target: &AnyObject = self;
        // SAFETY: `refresh:` is defined on this class with the NSTimer target signature.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                interval.as_secs_f64(),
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

/// VoiceOver reads the explicit accessibility label, which spells out the missing marker.
fn describe_row(item: &NSMenuItem, stat: &Stat) {
    item.setAccessibilityLabel(Some(&NSString::from_str(&stat.accessibility_label)));
    item.setAccessibilityHelp(Some(&NSString::from_str(&stat.target.hint())));
}

fn update_rows(menu: &NSMenu, entries: &[Entry]) {
    for (index, entry) in entries.iter().enumerate() {
        let Entry::Row(stat) = entry else {
            continue;
        };
        let Some(item) = isize::try_from(index)
            .ok()
            .and_then(|index| menu.itemAtIndex(index))
        else {
            continue;
        };
        item.setTitle(&NSString::from_str(&stat.title()));
        describe_row(&item, stat);
    }
}

/// Shows the status item and runs the application until it is quit.
pub fn run_menu_bar(monitor: Monitor<MacosSource>) -> ExitCode {
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!(
            "{}: the menu bar must be driven from the main thread",
            config::APP_NAME
        );
        return ExitCode::FAILURE;
    };

    let app = NSApplication::sharedApplication(mtm);
    // Accessory: no Dock icon, even when run unbundled.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let controller = MenuController::new(mtm, monitor);
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    menu.setAutoenablesItems(false);

    let status_item =
        NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    show_menu_bar_icon(&status_item, mtm);
    status_item.setMenu(Some(&menu));

    controller.ivars().menu.set(Some(menu));
    controller.ivars().status_item.set(Some(status_item));
    controller.dispatch(Event::Started);

    app.run();
    ExitCode::SUCCESS
}

/// Template SF Symbol (follows light/dark); falls back to a text title when it is unavailable.
/// <https://developer.apple.com/documentation/appkit/nsimage/init(systemsymbolname:accessibilitydescription:)>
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
