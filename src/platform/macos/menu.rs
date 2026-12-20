//! Status item, menu and timer. Sampling runs only between `menuWillOpen:` and `menuDidClose:`.
//! https://developer.apple.com/documentation/appkit/nsmenudelegate

use std::cell::Cell;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSImage, NSMenu, NSMenuDelegate,
    NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, ns_string,
};

use crate::config;
use crate::source::{Sampler, SysinfoSource};
use crate::stats::format::stats_from_sample;
use crate::stats::{Sample, Stat};

/// Delegate state. `Cell<Option<T>>` with take/set avoids shared ownership and interior borrows.
#[derive(Default)]
struct Ivars {
    sampler: Cell<Option<Sampler<SysinfoSource>>>,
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

    /// Shows the Stats as rows above the footer (separator and Quit item).
    /// While the row count is unchanged only the texts are updated, so an open menu does not
    /// get rebuilt under the pointer and assistive technology keeps its place.
    fn show(&self, stats: &[Stat]) {
        let Some(menu) = self.ivars().menu.take() else {
            return;
        };
        if menu.numberOfItems() == (stats.len() + FOOTER_ITEM_COUNT) as isize {
            update_rows(&menu, stats);
        } else {
            self.rebuild(&menu, stats);
        }
        self.ivars().menu.set(Some(menu));
    }

    fn rebuild(&self, menu: &NSMenu, stats: &[Stat]) {
        menu.removeAllItems();
        for stat in stats {
            menu.addItem(&self.row_item(stat));
        }
        menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
        menu.addItem(&self.quit_item());
    }

    fn row_item(&self, stat: &Stat) -> Retained<NSMenuItem> {
        // SAFETY: a nil action and an empty key equivalent are valid arguments.
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm()),
                &NSString::from_str(&row_title(stat)),
                None,
                ns_string!(""),
            )
        };
        item.setEnabled(false);
        item.setAccessibilityLabel(Some(&NSString::from_str(&stat.accessibility_label)));
        item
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

/// Separator and Quit item below the rows.
const FOOTER_ITEM_COUNT: usize = 2;

fn row_title(stat: &Stat) -> String {
    format!("{}: {}", stat.label, stat.value)
}

/// Rows are disabled, so VoiceOver reads the explicit accessibility label with spelled-out symbols.
fn update_rows(menu: &NSMenu, stats: &[Stat]) {
    for (index, stat) in stats.iter().enumerate() {
        let Some(item) = menu.itemAtIndex(index as isize) else {
            continue;
        };
        item.setTitle(&NSString::from_str(&row_title(stat)));
        item.setAccessibilityLabel(Some(&NSString::from_str(&stat.accessibility_label)));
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
