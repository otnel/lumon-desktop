//! LUMON icon set — inline SVG, monochrome via `currentColor`.
//! Stroke glyphs use Lucide geometry at 1.75 stroke width.

use rune::Icon;

/// LUMON "B3 Beacon" mark — the canonical web mark (`BrandMark`: raw kit paths rotated
/// 180° about 256,256), drawn in the element's colour so it adapts to light and dark themes.
pub const BEACON: Icon = Icon::svg(
    "lumon-beacon",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M 274 405 L 274 267 C 274 258 278 252 286 244 L 438 108 L 438 237 Z" fill="currentColor"/><path d="M 238 405 L 238 267 C 238 258 234 252 226 244 L 74 108 L 74 237 Z" fill="currentColor"/></svg>"#,
);

macro_rules! stroke_icon {
    ($name:ident, $id:literal, $body:literal) => {
        pub const $name: Icon = Icon::svg(
            $id,
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#,
                $body,
                "</svg>"
            ),
        );
    };
}

stroke_icon!(SIDEBAR_ICON, "lumon-sidebar",
    r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>"#);
stroke_icon!(HOME_ICON, "lumon-home",
    r#"<path d="M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8"/>"#);
stroke_icon!(ORDERS_ICON, "lumon-orders",
    r#"<path d="M4 2v20l2-1 2 1 2-1 2 1 2-1 2 1 2-1 2 1V2l-2 1-2-1-2 1-2-1-2 1-2-1-2 1Z"/><path d="M14 8H8"/><path d="M16 12H8"/><path d="M13 16H8"/>"#);
stroke_icon!(PRODUCTS_ICON, "lumon-products",
    r#"<path d="M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z"/><path d="M12 22V12"/><path d="m3.3 7 7.703 4.734a2 2 0 0 0 1.994 0L20.7 7"/><path d="m7.5 4.27 9 5.15"/>"#);
stroke_icon!(CUSTOMERS_ICON, "lumon-customers",
    r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><path d="M13 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z"/><path d="M22 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/>"#);
stroke_icon!(SETTINGS_ICON, "lumon-settings",
    r#"<path d="M21 4h-7"/><path d="M10 4H3"/><path d="M21 12h-9"/><path d="M8 12H3"/><path d="M21 20h-5"/><path d="M12 20H3"/><path d="M14 2v4"/><path d="M8 10v4"/><path d="M16 18v4"/>"#);
stroke_icon!(USER_ICON, "lumon-user",
    r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><path d="M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z"/>"#);
stroke_icon!(CHEVRON_RIGHT_ICON, "lumon-chevron-right",
    r#"<path d="m9 18 6-6-6-6"/>"#);
stroke_icon!(CHAT_ICON, "lumon-chat",
    r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#);
stroke_icon!(SEARCH_ICON, "lumon-search",
    r#"<path d="m21 21-4.34-4.34"/><path d="M16 11a5 5 0 1 1-10 0 5 5 0 0 1 10 0Z"/>"#);
stroke_icon!(MAP_PIN_ICON, "lumon-map-pin",
    r#"<path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0"/><path d="M12 13a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z"/>"#);
stroke_icon!(ACTIVITY_ICON, "lumon-activity",
    r#"<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>"#);
stroke_icon!(STORE_ICON, "lumon-store",
    r#"<path d="M3 9l1.5-5h15L21 9"/><path d="M4 9v11h16V9"/><path d="M9 20v-6h6v6"/>"#);
stroke_icon!(X_ICON, "lumon-x",
    r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#);
stroke_icon!(BAG_ICON, "lumon-bag",
    r#"<path d="M6 2 3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4Z"/><path d="M3 6h18"/><path d="M16 10a4 4 0 0 1-8 0"/>"#);
stroke_icon!(MINUS_ICON, "lumon-minus",
    r#"<path d="M5 12h14"/>"#);
stroke_icon!(PLUS_ICON, "lumon-plus",
    r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#);
stroke_icon!(CHECK_ICON, "lumon-check",
    r#"<path d="M20 6 9 17l-5-5"/>"#);
stroke_icon!(CHEVRON_DOWN_ICON, "lumon-chevron-down",
    r#"<path d="m6 9 6 6 6-6"/>"#);
stroke_icon!(HEART_ICON, "lumon-heart",
    r#"<path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/>"#);
stroke_icon!(STAR_ICON, "lumon-star",
    r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.123 2.123 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.123 2.123 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.122 2.122 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.122 2.122 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.122 2.122 0 0 0 1.597-1.16z"/>"#);
stroke_icon!(CLOCK_ICON, "lumon-clock",
    r#"<path d="M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20Z"/><path d="M12 6v6l4 2"/>"#);
stroke_icon!(ARROW_RIGHT_ICON, "lumon-arrow-right",
    r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#);
stroke_icon!(LOCATE_ICON, "lumon-locate",
    r#"<path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0"/><path d="M12 13a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z"/>"#);
stroke_icon!(TRASH_ICON, "lumon-trash",
    r#"<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#);
