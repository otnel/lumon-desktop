//! Explorar — full-page Cliente catalog browser.
//!
//! Browses the real bundled catalog (`src/catalog.rs`): text search, product-
//! derived categories (only categories with at least one product), businesses
//! and price sort. Every product row opens the product virtual window. Filters
//! live in the shared session `State` (`search`, `category`,
//! `business_filter`, `sort`).

use rune::{Align, El, ScrollSpec, SurfaceFit, col, el, icon, row, text};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::X_ICON;
use crate::shop::ProductView;
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

const CARD_W: f32 = 300.0;
const CARD_H: f32 = 92.0;
const THUMB: f32 = 64.0;
const FILTER_LABEL_W: f32 = 82.0;

/// Full-page catalog browser for Cliente.
pub fn explore_panel(s: &State, t: &Tokens) -> El {
    let cats = home::product_categories();
    let selected_category = if s.category == 0 {
        None
    } else {
        cats.get(s.category - 1).map(|(name, _, _)| name.clone())
    };
    let business_filter = s
        .business_filter
        .and_then(|idx| catalog::BUSINESSES.get(idx))
        .map(|b| b.name);
    let query = s.search.text.trim().to_lowercase();

    let mut visible: Vec<(usize, &catalog::Product)> = catalog::PRODUCTS
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            selected_category
                .as_deref()
                .is_none_or(|name| p.category == name)
        })
        .filter(|(_, p)| business_filter.is_none_or(|name| p.business == name))
        .filter(|(_, p)| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.business.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
        })
        .collect();
    match s.sort {
        1 => visible.sort_by(|a, b| a.1.price.cmp(&b.1.price)),
        2 => visible.sort_by(|a, b| b.1.price.cmp(&a.1.price)),
        _ => {}
    }

    let count_label = match visible.len() {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    };

    let header = row()
        .key("explore-header")
        .w_full()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(
            col()
                .gap(1.0)
                .child(
                    text("CATÁLOGO COMPLETO")
                        .font(theme::EYEBROW)
                        .color(t.accent_text),
                )
                .child(text("Explorar").font(theme::SECTION_TITLE).color(t.text)),
        )
        .child(
            text(count_label)
                .font(theme::CAPTION)
                .color(t.text_secondary),
        );

    let mut cat_pills = row().key("explore-cats").flex_wrap().gap(6.0);
    cat_pills = cat_pills.child(filter_pill(
        "explore-cat-all",
        "Todas",
        s.category == 0,
        t,
        |state: &mut State| {
            state.category = 0;
            state.business_filter = None;
        },
    ));
    for (idx, (name, count, _)) in cats.iter().enumerate() {
        let selected = s.category == idx + 1;
        let next = idx + 1;
        cat_pills = cat_pills.child(filter_pill(
            format!("explore-cat-{next}"),
            format!("{name} ({count})"),
            selected,
            t,
            move |state: &mut State| {
                state.category = next;
                state.business_filter = None;
            },
        ));
    }

    let mut biz_pills = row().key("explore-biz").flex_wrap().gap(6.0);
    biz_pills = biz_pills.child(filter_pill(
        "explore-biz-all",
        "Todos",
        s.business_filter.is_none(),
        t,
        |state: &mut State| state.business_filter = None,
    ));
    for (idx, business) in catalog::BUSINESSES.iter().enumerate() {
        let selected = s.business_filter == Some(idx);
        biz_pills = biz_pills.child(filter_pill(
            format!("explore-biz-{idx}"),
            business.name,
            selected,
            t,
            move |state: &mut State| {
                state.business_filter = if state.business_filter == Some(idx) {
                    None
                } else {
                    Some(idx)
                };
            },
        ));
    }

    let mut sort_pills = row().key("explore-sort").flex_wrap().gap(6.0);
    for (idx, label) in ["Relevancia", "Precio ↑", "Precio ↓"].iter().enumerate() {
        let selected = s.sort == idx;
        sort_pills = sort_pills.child(filter_pill(
            format!("explore-sort-{idx}"),
            *label,
            selected,
            t,
            move |state: &mut State| state.sort = idx,
        ));
    }

    let filters = col()
        .key("explore-filters")
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(filter_row(
            "explore-filter-cats",
            "Categorías",
            cat_pills,
            t,
        ))
        .child(filter_row("explore-filter-biz", "Negocios", biz_pills, t))
        .child(filter_row("explore-filter-sort", "Ordenar", sort_pills, t));

    let body = if visible.is_empty() {
        empty_state(t)
    } else {
        let mut grid = row().key("explore-grid").w_full().flex_wrap().gap(10.0);
        for (idx, product) in visible {
            grid = grid.child(product_row(s, idx, product, t));
        }
        grid
    };

    let content = col()
        .key("explore-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(14.0)
        .child(header)
        .child(filters)
        .child(body);

    panel_shell("panel-left", t).child(content)
}

fn filter_row(key: &'static str, label: &'static str, pills: El, t: &Tokens) -> El {
    row()
        .key(key)
        .w_full()
        .items_start()
        .gap(10.0)
        .child(
            row()
                .w(FILTER_LABEL_W)
                .h(28.0)
                .center_y()
                .child(text(label).font(theme::CARD_TITLE).color(t.text)),
        )
        .child(pills.grow(1.0).min_w(0.0))
}

fn filter_pill(
    key: impl Into<String>,
    label: impl Into<String>,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let key: String = key.into();
    let label = label.into();
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label.clone())
            .checked(selected)
            .focusable(true)
            .h(28.0)
            .px(11.0)
            .radius(14.0)
            .center_y()
            .fill(if selected { t.accent } else { t.panel })
            .border(1.0, if selected { t.accent } else { t.panel_border })
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .hover_fill(if selected {
                t.accent_hover
            } else {
                t.control_strong
            })
            .on_press(on_press)
            .child(text(label).font(theme::TAB_LABEL).color(if selected {
                t.on_accent
            } else {
                t.text_secondary
            })),
    )
}

fn product_row(s: &State, idx: usize, p: &catalog::Product, t: &Tokens) -> El {
    let price = home::format_price(p.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let option_count: usize = p.options.iter().map(|g| g.choices.len()).sum();

    let thumb = el()
        .key("thumb")
        .size(THUMB, THUMB)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(t.control_strong)
        .child(match photo {
            Some(image) => el()
                .key("photo")
                .w_full()
                .h_full()
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
            None => el()
                .key("photo-skeleton")
                .w_full()
                .h_full()
                .fill(t.control_strong),
        });

    let mut top = row()
        .key("explore-meta-top")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(
            text(p.category.to_uppercase())
                .font(theme::EYEBROW)
                .color(t.accent_text)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    if option_count > 0 {
        top = top.child(
            row()
                .key(format!("explore-options-{idx}"))
                .h(18.0)
                .px(6.0)
                .radius(9.0)
                .center_y()
                .fill(t.accent_soft)
                .child(
                    text(format!("{option_count} opciones"))
                        .font(theme::CHIP_SUB)
                        .color(t.accent_text),
                ),
        );
    }

    let meta = col()
        .key("explore-meta")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .justify_center()
        .gap(1.0)
        .child(top)
        .child(
            text(p.name)
                .font(theme::CARD_TITLE)
                .color(t.text)
                .wrap()
                .max_lines(2),
        )
        .child(
            row()
                .key("explore-meta-bottom")
                .w_full()
                .center_y()
                .gap(6.0)
                .child(text(price.clone()).font(theme::PRICE).color(t.text))
                .child(
                    text(p.business)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );

    interactive(
        row()
            .key(format!("explore-product-{idx}"))
            .role("button")
            .label(format!("{} — {} — {}", p.name, p.business, price))
            .focusable(true)
            .w(CARD_W)
            .h(CARD_H)
            .py(6.0)
            .px(10.0)
            .gap(10.0)
            .radius(14.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(14.0)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.product_view = Some(ProductView::new(idx));
            })
            .child(thumb)
            .child(meta),
    )
}

fn empty_state(t: &Tokens) -> El {
    col()
        .key("explore-empty")
        .w_full()
        .py(28.0)
        .center()
        .gap(8.0)
        .child(icon(&X_ICON, 34.0).color(t.text_secondary))
        .child(
            text("Sin resultados")
                .font(theme::PANEL_TITLE)
                .color(t.text),
        )
        .child(
            text("Prueba con otra categoría, negocio o término de búsqueda.")
                .font(theme::BODY)
                .color(t.text_secondary)
                .align(Align::Center)
                .wrap(),
        )
        .child(interactive(
            row()
                .key("explore-clear")
                .role("button")
                .label("Limpiar filtros")
                .focusable(true)
                .h(34.0)
                .px(14.0)
                .gap(6.0)
                .radius(17.0)
                .center_y()
                .fill(t.accent_soft)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| {
                    state.search.replace_text("");
                    state.category = 0;
                    state.business_filter = None;
                })
                .child(icon(&X_ICON, 12.0).color(t.accent_text))
                .child(
                    text("Limpiar filtros")
                        .font(theme::TAB_LABEL)
                        .color(t.accent_text),
                ),
        ))
}
