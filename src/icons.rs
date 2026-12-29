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
stroke_icon!(MAXIMIZE_ICON, "lumon-maximize",
    r#"<rect width="14" height="14" x="5" y="5" rx="2"/>"#);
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
stroke_icon!(CHEVRON_LEFT_ICON, "lumon-chevron-left",
    r#"<path d="m15 18-6-6 6-6"/>"#);
stroke_icon!(ARROW_UP_DOWN_ICON, "lumon-arrow-up-down",
    r#"<path d="m21 16-4 4-4-4"/><path d="M17 20V4"/><path d="m3 8 4-4 4 4"/><path d="M7 4v16"/>"#);
stroke_icon!(SLIDERS_ICON, "lumon-sliders",
    r#"<path d="M21 4h-7"/><path d="M10 4H3"/><path d="M21 12h-9"/><path d="M8 12H3"/><path d="M21 20h-5"/><path d="M12 20H3"/><path d="M14 2v4"/><path d="M8 10v4"/><path d="M16 18v4"/>"#);
stroke_icon!(FLASK_ICON, "lumon-flask",
    r#"<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>"#);
stroke_icon!(TERMINAL_ICON, "lumon-terminal",
    r#"<path d="m4 17 6-6-6-6"/><path d="M12 19h8"/>"#);
stroke_icon!(BANKNOTE_ICON, "lumon-banknote",
    r#"<rect width="20" height="12" x="2" y="6" rx="2"/><path d="M12 14a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z"/><path d="M6 12h.01"/><path d="M18 12h.01"/>"#);
stroke_icon!(CREDIT_CARD_ICON, "lumon-credit-card",
    r#"<rect width="20" height="14" x="2" y="5" rx="2"/><path d="M2 10h20"/>"#);
stroke_icon!(TRUCK_ICON, "lumon-truck",
    r#"<path d="M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2"/><path d="M15 18H9"/><path d="M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14"/><path d="M17 20a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z"/><path d="M7 20a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z"/>"#);
stroke_icon!(BELL_ICON, "lumon-bell",
    r#"<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>"#);
stroke_icon!(COMMAND_ICON, "lumon-command",
    r#"<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>"#);
stroke_icon!(TAG_ICON, "lumon-tag",
    r#"<path d="M12.586 2.586A2 2 0 0 0 11.172 2H4a2 2 0 0 0-2 2v7.172a2 2 0 0 0 .586 1.414l8.704 8.704a2.426 2.426 0 0 0 3.42 0l6.58-6.58a2.426 2.426 0 0 0 0-3.42z"/><path d="M7.5 7.5h.01"/>"#);
stroke_icon!(INFO_ICON, "lumon-info",
    r#"<path d="M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20Z"/><path d="M12 16v-4"/><path d="M12 8h.01"/>"#);
stroke_icon!(ALERT_ICON, "lumon-alert",
    r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>"#);
stroke_icon!(REPEAT_ICON, "lumon-repeat",
    r#"<path d="m17 2 4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14"/><path d="m7 22-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/>"#);
stroke_icon!(CHECK_CIRCLE_ICON, "lumon-check-circle",
    r#"<path d="M21.801 10A10 10 0 1 1 17 3.335"/><path d="m9 11 3 3L22 4"/>"#);
stroke_icon!(COPY_ICON, "lumon-copy",
    r#"<rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#);
stroke_icon!(WALLET_ICON, "lumon-wallet",
    r#"<path d="M19 7V4a1 1 0 0 0-1-1H5a2 2 0 0 0 0 4h15a1 1 0 0 1 1 1v4h-3a2 2 0 0 0 0 4h3a1 1 0 0 0 1-1v-2a1 1 0 0 0-1-1"/><path d="M3 5v14a2 2 0 0 0 2 2h15a1 1 0 0 0 1-1v-4"/>"#);
stroke_icon!(SHIELD_ICON, "lumon-shield",
    r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>"#);
stroke_icon!(SUN_ICON, "lumon-sun",
    r#"<path d="M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#);
stroke_icon!(MOON_ICON, "lumon-moon",
    r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#);
stroke_icon!(MONITOR_ICON, "lumon-monitor",
    r#"<rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8"/><path d="M12 17v4"/>"#);
stroke_icon!(PALETTE_ICON, "lumon-palette",
    r#"<path d="M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z"/><path d="M13.5 6.5h.01"/><path d="M17.5 10.5h.01"/><path d="M8.5 7.5h.01"/><path d="M6.5 12.5h.01"/>"#);
stroke_icon!(LAYERS_ICON, "lumon-layers",
    r#"<path d="m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>"#);
stroke_icon!(COMPASS_ICON, "lumon-compass",
    r#"<path d="M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20Z"/><path d="m16.24 7.76-2.12 6.36-6.36 2.12 2.12-6.36 6.36-2.12Z"/>"#);
stroke_icon!(FILTER_ICON, "lumon-filter",
    r#"<path d="M22 3H2l8 9.46V19l4 2v-8.54Z"/>"#);
stroke_icon!(SHARE_ICON, "lumon-share",
    r#"<path d="M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8"/><path d="m16 6-4-4-4 4"/><path d="M12 2v13"/>"#);
stroke_icon!(DOWNLOAD_ICON, "lumon-download",
    r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>"#);
stroke_icon!(LOCK_ICON, "lumon-lock",
    r#"<rect width="18" height="11" x="3" y="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#);
stroke_icon!(MAIL_ICON, "lumon-mail",
    r#"<rect width="20" height="16" x="2" y="4" rx="2"/><path d="m22 7-8.97 5.7a1.94 1.94 0 0 1-2.06 0L2 7"/>"#);
stroke_icon!(PHONE_ICON, "lumon-phone",
    r#"<path d="M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72 12.84 12.84 0 0 0 .7 2.81 2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45 12.84 12.84 0 0 0 2.81.7A2 2 0 0 1 22 16.92z"/>"#);
stroke_icon!(MESSAGE_ICON, "lumon-message",
    r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#);
stroke_icon!(SEND_ICON, "lumon-send",
    r#"<path d="M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z"/><path d="m21.854 2.147-10.94 10.939"/>"#);
stroke_icon!(EDIT_ICON, "lumon-edit",
    r#"<path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4Z"/>"#);
stroke_icon!(EYE_ICON, "lumon-eye",
    r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><path d="M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Z"/>"#);
stroke_icon!(BOOKMARK_ICON, "lumon-bookmark",
    r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>"#);
stroke_icon!(FLAME_ICON, "lumon-flame",
    r#"<path d="M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5Z"/>"#);
stroke_icon!(GIFT_ICON, "lumon-gift",
    r#"<rect x="3" y="8" width="18" height="4" rx="1"/><path d="M12 8v13"/><path d="M19 12v7a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-7"/><path d="M7.5 8a2.5 2.5 0 0 1 0-5A4.8 8 0 0 1 12 8a4.8 8 0 0 1 4.5-5 2.5 2.5 0 0 1 0 5"/>"#);
stroke_icon!(PERCENT_ICON, "lumon-percent",
    r#"<path d="M19 5 5 19"/><path d="M6.5 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z"/><path d="M17.5 20a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z"/>"#);
stroke_icon!(BOLT_ICON, "lumon-bolt",
    r#"<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/>"#);
stroke_icon!(CHEVRONS_RIGHT_ICON, "lumon-chevrons-right",
    r#"<path d="m6 17 5-5-5-5"/><path d="m13 17 5-5-5-5"/>"#);
stroke_icon!(USER_PLUS_ICON, "lumon-user-plus",
    r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><path d="M13 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z"/><path d="M19 8v6"/><path d="M22 11h-6"/>"#);
stroke_icon!(LOADER_ICON, "lumon-loader",
    r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"/>"#);
stroke_icon!(GRID_ICON, "lumon-grid",
    r#"<rect width="7" height="7" x="3" y="3" rx="1"/><rect width="7" height="7" x="14" y="3" rx="1"/><rect width="7" height="7" x="14" y="14" rx="1"/><rect width="7" height="7" x="3" y="14" rx="1"/>"#);
stroke_icon!(LIST_ICON, "lumon-list",
    r#"<path d="M3 12h.01"/><path d="M3 18h.01"/><path d="M3 6h.01"/><path d="M8 12h13"/><path d="M8 18h13"/><path d="M8 6h13"/>"#);
stroke_icon!(PIN_ICON, "lumon-pin",
    r#"<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#);
stroke_icon!(GLOBE_ICON, "lumon-globe",
    r#"<path d="M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20Z"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>"#);
