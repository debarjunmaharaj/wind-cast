//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod editor;
pub mod emoji;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod mlt;
pub mod quickadd;
pub mod rainmeter;
pub mod release;
pub mod removal;
pub mod search;
pub mod skins;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod themes;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use wind_cast_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Wind-cast";
pub const BRAND_URL: &str = "https://www.netfie.com";
pub const BRAND_DOMAIN: &str = "www.netfie.com";
