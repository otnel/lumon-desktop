//! Explorar — scale-ready Cliente browsing workspace.
//!
//! Search stays in the header even when filters are hidden. Photo cards and
//! compact rows share a single filtered result set, virtual grid and page limit.
//! In split view the filter panel can temporarily replace the results.
//!
//! Filter state lives in `State` (`search`, `category`, `business_filter`,
//! `sort`, `only_favorites`, `explore_price`, `explore_distance`,
//! `explore_biz_query`, `explore_limit`, `explore_filters_open`).

use std::collections::{HashMap, HashSet};

use rune::{Align, Color, El, ScrollSpec, Tx, col, el, icon, row, text, text_input};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::{
    FILTER_ICON, GRID_ICON, HEART_ICON, LIST_ICON, SEARCH_ICON, STORE_ICON, X_ICON,
};
use crate::index;
use crate::location;
use crate::marketplace_ui::{self, ProductCardOptions};
use crate::theme::{self, Tokens};
use crate::ui::{self, ButtonSize, ButtonTone};
use crate::view::{interactive, panel_shell};

const FILTER_COL_W: f32 = 236.0;
const GRID_GAP: f32 = 12.0;
const ROW_MIN_W: f32 = 300.0;
const ROW_H: f32 = 92.0;
const THUMB: f32 = 64.0;
const PAGE_SIZE: usize = 24;
/// Bounded category list viewport: Todas + sector heading + first categories.
const CAT_LIST_H: f32 = 136.0;
/// Bounded business list viewport when no storefront action is shown.
const BIZ_LIST_H: f32 = 102.0;
/// Bounded business list viewport while "Abrir tienda" occupies the gap.
const BIZ_OPEN_LIST_H: f32 = 84.0;
/// Maximum business rows rendered at once; the search capsule narrows the list.
const BIZ_LIMIT: usize = 40;
const SORT_LABELS: [&str; 5] = ["Relevancia", "Precio ↑", "Precio ↓", "Distancia", "Calificación"];
const DISTANCE_LABELS: [&str; 3] = ["Todas", "Hasta 1 km", "Hasta 3 km"];

use std::{cell::RefCell, rc::Rc};

/// A single entry per surface. Scrolling, opening a dialog or changing
/// appearance can reuse the result without retaining a history of queries.
#[derive(PartialEq)]
struct Query {
    revision: u64,
    term: String,
    business_term: String,
    storefront: (Option<usize>, usize, String),
    category: usize,
    business: Option<usize>,
    sort: usize,
    price: usize,
    distance: usize,
    origin: Option<(f32, f32)>,
    favorites: Option<Vec<usize>>,
}

pub(crate) struct Cached<T>(RefCell<Option<(Query, Rc<T>)>>);

impl<T> Default for Cached<T> {
    fn default() -> Self {
        Self(RefCell::new(None))
    }
}

impl<T> Cached<T> {
    pub(crate) fn get(&self, s: &State, compute: impl FnOnce() -> T) -> Rc<T> {
        let key = Query {
            revision: catalog::revision(),
            storefront: (
                s.business_view,
                s.storefront_category,
                s.storefront_query.text.trim().to_owned(),
            ),
            term: s.search.text.trim().to_owned(),
            business_term: s.explore_biz_query.text.trim().to_owned(),
            category: s.category,
            business: s.business_filter,
            sort: s.sort,
            price: s.explore_price,
            distance: s.explore_distance,
            origin: location::user_point(s),
            favorites: s.only_favorites.then(|| s.favorites.clone()),
        };
        if let Some((old, value)) = self.0.borrow().as_ref()
            && old == &key
        {
            return value.clone();
        }
        let value = Rc::new(compute());
        self.0.replace(Some((key, value.clone())));
        value
    }
}

#[derive(Default)]
pub struct ResultsCache {
    home: Cached<Vec<usize>>,
    pub(crate) hero: Cached<[home::HeroSlide; home::HERO_SLIDES]>,
    pub(crate) nearby: Cached<Vec<(usize, &'static catalog::Business, f32)>>,
    pub(crate) storefront: Cached<crate::storefront::Listing>,
    explore: Cached<Matches>,
}

impl ResultsCache {
    pub fn home(&self, s: &State, find: impl FnOnce() -> Vec<usize>) -> Rc<Vec<usize>> {
        self.home.get(s, find)
    }
}

struct Matches {
    visible: Vec<(usize, f32)>,
    businesses: Vec<(usize, f32)>,
    query_counts: Option<HashMap<&'static str, usize>>,
    matched_query_total: Option<usize>,
}

fn collect_results(s: &State) -> Matches {
    let trimmed_query = s.search.text.trim();
    let query_active = !trimmed_query.is_empty();
    let search_hits = if query_active {
        Some(index::search_products(trimmed_query))
    } else {
        None
    };
    let matched_query_total = search_hits.as_ref().map(Vec::len);
    let query_counts: Option<HashMap<&'static str, usize>> = search_hits.as_ref().map(|hits| {
        let mut counts: HashMap<&'static str, usize> = HashMap::new();
        for &idx in hits {
            if let Some(product) = catalog::products().get(idx) {
                *counts.entry(product.category).or_insert(0) += 1;
            }
        }
        counts
    });

    let cats = index::categories();
    let selected_category_name = if s.category == 0 {
        None
    } else {
        cats.get(s.category - 1).map(|info| info.name)
    };
    let invalid_category = s.category != 0 && selected_category_name.is_none();
    let selected_business = s
        .business_filter
        .and_then(|idx| catalog::businesses().get(idx));
    let invalid_business = s.business_filter.is_some() && selected_business.is_none();
    let selected_business_name = selected_business.map(|business| business.name);

    let price_band = s.explore_price.min(3);
    let distance_band = s.explore_distance.min(2);
    let sort = s.sort.min(SORT_LABELS.len() - 1);
    let need_distance = distance_band != 0 || sort == 3;

    let candidates: Vec<usize> = if invalid_category || invalid_business {
        Vec::new()
    } else if let Some(hits) = search_hits {
        hits
    } else if let Some(idx) = s.business_filter {
        index::business_products(idx).to_vec()
    } else if s.category != 0 {
        index::category_products(s.category).to_vec()
    } else {
        (0..catalog::products().len()).collect()
    };

    let favorites = s
        .only_favorites
        .then(|| s.favorites.iter().copied().collect::<HashSet<_>>());
    let mut visible: Vec<(usize, f32)> = Vec::new();
    for idx in candidates {
        let Some(product) = catalog::products().get(idx) else {
            continue;
        };
        if let Some(name) = selected_category_name {
            if product.category != name {
                continue;
            }
        }
        if let Some(name) = selected_business_name {
            if product.business != name {
                continue;
            }
        }
        if favorites.as_ref().is_some_and(|set| !set.contains(&idx)) {
            continue;
        }
        if !price_matches(price_band, product.price) {
            continue;
        }
        let distance = if need_distance {
            index::product_distance(location::user_point(s), idx)
        } else {
            0.0
        };
        if !distance_matches(distance_band, distance) {
            continue;
        }
        visible.push((idx, distance));
    }

    match sort {
        1 => visible.sort_by(|a, b| {
            catalog::products()[a.0]
                .price
                .cmp(&catalog::products()[b.0].price)
                .then_with(|| a.0.cmp(&b.0))
        }),
        2 => visible.sort_by(|a, b| {
            catalog::products()[b.0]
                .price
                .cmp(&catalog::products()[a.0].price)
                .then_with(|| a.0.cmp(&b.0))
        }),
        3 => visible.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0))),
        4 => {
            let ratings: HashMap<&str, (f32, u32)> = catalog::businesses()
                .iter()
                .map(|business| (business.name, (business.rating, business.rating_count)))
                .collect();
            visible.sort_by(|a, b| {
                let (rating_a, count_a) = ratings
                    .get(catalog::products()[a.0].business)
                    .copied()
                    .unwrap_or((0.0, 0));
                let (rating_b, count_b) = ratings
                    .get(catalog::products()[b.0].business)
                    .copied()
                    .unwrap_or((0.0, 0));
                rating_b
                    .total_cmp(&rating_a)
                    .then_with(|| count_b.cmp(&count_a))
                    .then_with(|| a.0.cmp(&b.0))
            });
        }
        _ => {}
    }

    let folded_biz_query = index::fold(s.explore_biz_query.text.trim());
    let mut businesses: Vec<(usize, f32)> = catalog::businesses()
        .iter()
        .enumerate()
        .filter(|(_, business)| {
            folded_biz_query.is_empty() || index::fold(business.name).contains(&folded_biz_query)
        })
        .map(|(idx, _)| (idx, index::business_distance(location::user_point(s), idx)))
        .collect();
    // Preserve the exact count while ranking only the rows the picker can show.
    let nearest = |a: &(usize, f32), b: &(usize, f32)| {
        a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0))
    };
    if businesses.len() > BIZ_LIMIT {
        businesses.select_nth_unstable_by(BIZ_LIMIT, nearest);
    }
    let shown = BIZ_LIMIT.min(businesses.len());
    businesses[..shown].sort_unstable_by(nearest);

    Matches {
        visible,
        businesses,
        query_counts,
        matched_query_total,
    }
}

/// Full-page browsing workspace for Cliente.
pub fn explore_panel(s: &State, t: &Tokens, width: f32) -> El {
    if catalog::products().is_empty() || catalog::businesses().is_empty() {
        return panel_shell("panel-left", t).child(crate::home::catalog_wait_panel(s, t));
    }
    let trimmed_query = s.search.text.trim();
    let query_active = !trimmed_query.is_empty();
    let cats = index::categories();
    let price_band = s.explore_price.min(3);
    let distance_band = s.explore_distance.min(2);
    let sort = s.sort.min(SORT_LABELS.len() - 1);
    let matches = s.results.explore.get(s, || collect_results(s));
    let Matches {
        visible,
        businesses,
        query_counts,
        matched_query_total,
    } = matches.as_ref();
    let visible_count = visible.len();
    let total_products = catalog::products().len();
    let result_filters_active = query_active
        || s.category != 0
        || s.business_filter.is_some()
        || price_band != 0
        || distance_band != 0
        || s.only_favorites;
    let sort_active = sort != 0;
    // A query has its own visible field, even when all filter groups are hidden.
    let active_control_count = (s.category != 0) as usize
        + s.business_filter.is_some() as usize
        + (price_band != 0) as usize
        + (distance_band != 0) as usize
        + s.only_favorites as usize
        + sort_active as usize;

    let count_label = if result_filters_active {
        format!(
            "{} de {} {}",
            visible_count,
            total_products,
            if total_products == 1 {
                "producto"
            } else {
                "productos"
            }
        )
    } else {
        product_count_label(visible_count)
    };

    let narrow = width < FILTER_COL_W + ROW_MIN_W + GRID_GAP;
    let open = s.explore_filters_open && (!narrow || s.disclosure.narrow_filters);
    let filters_only = narrow && open;
    let header = toolbar(
        s,
        t,
        width,
        count_label,
        filters_toggle(open, narrow, active_control_count, t),
        filters_only,
    );

    let mut content = col()
        .key("explore-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .gap(12.0)
        .child(header);
    if active_control_count > 0 {
        content = content.child(active_filters_row(
            s,
            t,
            cats,
            price_band,
            distance_band,
            sort,
            filters_only || visible_count > 0,
        ));
    }

    let mut body = row()
        .key("explore-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(GRID_GAP);
    if open {
        let filters = filter_column(
            s,
            t,
            cats,
            query_counts.as_ref(),
            *matched_query_total,
            businesses,
            price_band,
            distance_band,
            sort,
        );
        body = body.child(if filters_only {
            filters.w_full()
        } else {
            filters.w(FILTER_COL_W)
        });
    }
    if !filters_only {
        let remaining = if open {
            width - FILTER_COL_W - GRID_GAP
        } else {
            width
        };
        body = body.child(results_pane(s, t, matches.clone(), remaining));
    }
    content = content.child(body);

    panel_shell("panel-left", t).child(content)
}

fn toolbar(
    s: &State,
    t: &Tokens,
    width: f32,
    count: String,
    filters: El,
    filters_only: bool,
) -> El {
    let heading = row()
        .key("explore-header-meta")
        .center_y()
        .min_w(0.0)
        .gap(10.0)
        .child(home::section_heading("CATÁLOGO COMPLETO", "Explorar", t))
        .child(
            ui::count_text(count.clone(), t)
                .shrink()
                .min_w(0.0)
                .truncate()
                .help_when_truncated(count),
        );
    let tools = row()
        .key("explore-tools")
        .min_w(0.0)
        .center_y()
        .gap(8.0)
        .child(search_field(s, t, width))
        .child(filters);

    // Align the field with the results. In split view give it a full row
    // alongside the filter button, even with a query and its clear action.
    if width >= 640.0 {
        row()
            .key("explore-header")
            .w_full()
            .center_y()
            .gap(GRID_GAP)
            .child(heading.w(FILTER_COL_W))
            .child(tools.grow(1.0).child(layout_picker(s, t)))
    } else {
        let mut title = row().w_full().center_y().gap(8.0).child(heading.grow(1.0));
        if !filters_only {
            title = title.child(layout_picker(s, t));
        }
        col()
            .key("explore-header")
            .w_full()
            .gap(8.0)
            .child(title)
            .child(tools.w_full())
    }
}

fn layout_picker(s: &State, t: &Tokens) -> El {
    let mut choices = Vec::new();
    for (list, key, label, glyph) in [
        (false, "explore-view-grid", "Vista de cuadrícula", &GRID_ICON),
        (true, "explore-view-list", "Vista de lista", &LIST_ICON),
    ] {
        let selected = s.disclosure.explore_list == list;
        let button = el()
            .key(key)
            .role("radio")
            .label(label)
            .help(label)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .size(36.0, 32.0)
            .center()
            .radius(ui::CONTROL_RADIUS)
            .fill(if selected { t.accent_soft } else { t.panel })
            .border(
                1.0,
                if selected { t.panel_border } else { Color::TRANSPARENT },
            )
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| state.disclosure.explore_list = list)
            .child(icon(glyph, 16.0).color(if selected {
                t.accent_text
            } else {
                t.text_secondary
            }));
        choices.push(interactive(ui::focus_compact(button, t)));
    }
    ui::choice_group("explore-layout", "Vista de productos", true, choices).gap(2.0)
}

fn restart_results(state: &mut State, tx: &mut Tx) {
    state.explore_limit = PAGE_SIZE;
    tx.scroll_to_instant("explore-results-scroll", 0.0, 0.0);
}

fn change_filter(update: impl Fn(&mut State) + 'static) -> impl Fn(&mut State, &mut Tx) {
    move |state, tx| {
        update(state);
        restart_results(state, tx);
    }
}

fn filter_column(
    s: &State,
    t: &Tokens,
    cats: &'static [index::CategoryInfo],
    query_counts: Option<&HashMap<&'static str, usize>>,
    matched_query_total: Option<usize>,
    businesses: &[(usize, f32)],
    price_band: usize,
    distance_band: usize,
    sort: usize,
) -> El {
    let favorite = s.only_favorites;
    let favorites_toggle = interactive(
        selectable_base(
            "explore-fav-filter".to_string(),
            "Solo favoritos".to_string(),
            favorite,
            t,
            |state: &mut State| {
                state.only_favorites = !state.only_favorites;
            },
        )
        .child(icon(&HEART_ICON, 13.0).color(if favorite {
            t.accent_text
        } else {
            t.text_secondary
        }))
        .child(
            text("Favoritos")
                .font(theme::TAB_LABEL)
                .color(if favorite { t.accent_text } else { t.text })
                .grow(1.0),
        ),
    );

    let mut inner = col()
        .key("explore-filters-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(12.0)
        .gap(4.0)
        .child(favorites_toggle);
    let sections = [
        ("explore-toggle-category", "Categorías"),
        ("explore-toggle-business", "Negocios"),
        ("explore-toggle-price", "Precio"),
        ("explore-toggle-distance", "Distancia"),
        ("explore-toggle-sort", "Ordenar"),
    ];
    for (i, (key, title)) in sections.into_iter().enumerate() {
        let open = !s.disclosure.filters[i];
        inner = inner.child(separator(t)).child(crate::ui::disclosure(
            key,
            title,
            open,
            t,
            move |state| state.disclosure.filters[i] = open,
        ));
        if open {
            inner = inner.child(match i {
                0 => categories_group(s, t, cats, query_counts, matched_query_total),
                1 => businesses_group(s, t, businesses),
                2 => price_group(price_band, t),
                3 if location::user_point(s).is_none() => crate::ui::quiet_action(
                    "explore-choose-location",
                    "Elegir ubicación",
                    "Elegir ubicación para filtrar por distancia",
                    location::open_modal,
                    t,
                ),
                3 => distance_group(distance_band, t),
                _ => sort_group(s, sort, t),
            });
        }
    }

    col()
        .key("explore-filters")
        .h_full()
        .min_h(0.0)
        .padding(12.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(inner)
}

fn separator(t: &Tokens) -> El {
    el().w_full().h(1.0).fill(t.divider)
}

fn search_field(s: &State, t: &Tokens, width: f32) -> El {
    let placeholder = if width < 400.0 {
        "Buscar…"
    } else if width < 720.0 {
        "Buscar productos…"
    } else {
        "Buscar en el catálogo…"
    };
    let mut field = row()
        .key("explore-search")
        .grow(1.0)
        .min_w(0.0)
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.focus)
        .focus_within_ring_except("explore-search-clear")
        .pl(12.0)
        .pr(4.0)
        .gap(8.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 17.0).color(t.text_secondary))
        .child(
            text_input(&s.search, theme::BODY)
                .key("explore-search-input")
                .label("Buscar productos o negocios")
                .placeholder(placeholder, t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .min_w(0.0)
                .shrink()
                .h(32.0)
                .on_input_change(restart_results)
                .on_submit(|state: &mut State, tx: &mut Tx| {
                    let query = state.search.text.trim().to_owned();
                    crate::palette::record_search(state, &query);
                    restart_results(state, tx);
                })
                .on_edit(|state: &mut State| &mut state.search),
        );
    if !s.search.text.is_empty() {
        field = field.child(interactive(
            el().key("explore-search-clear")
                .role("button")
                .label("Limpiar búsqueda")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .size(32.0, 32.0)
                .radius(ui::CONTROL_RADIUS)
                .center()
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State, tx: &mut Tx| {
                    state.search.replace_text("");
                    restart_results(state, tx);
                    tx.focus("explore-search-input", false);
                })
                .child(icon(&X_ICON, 14.0).color(t.text_secondary)),
        ));
    }
    field
}

fn categories_group(
    s: &State,
    t: &Tokens,
    cats: &'static [index::CategoryInfo],
    query_counts: Option<&HashMap<&'static str, usize>>,
    matched_query_total: Option<usize>,
) -> El {
    let count_for = |info: &index::CategoryInfo| -> usize {
        match query_counts {
            Some(counts) => counts.get(info.name).copied().unwrap_or(0),
            None => info.count,
        }
    };
    let all_count = matched_query_total.unwrap_or(catalog::products().len());
    let all_selected = s.category == 0;

    let mut list = col()
        .key("explore-cats")
        .w_full()
        .max_h(CAT_LIST_H)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(2.0)
        .child(interactive(
            selectable_base(
                "explore-cat-all".to_string(),
                "Todas las categorías".to_string(),
                all_selected,
                t,
                |state: &mut State| {
                    state.category = 0;
                },
            )
            .child(
                text("Todas")
                    .font(theme::TAB_LABEL)
                    .color(if all_selected { t.accent_text } else { t.text })
                    .grow(1.0),
            )
            .child(
                text(all_count.to_string())
                    .font(theme::CHIP_SUB)
                    .color(if all_selected {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }),
            ),
        ));

    // Sector headings group their categories in first-seen order while each
    // row keeps its one-based index for `index::category_products`.
    let mut sectors: Vec<(&'static str, Vec<(usize, &'static index::CategoryInfo)>)> = Vec::new();
    for (pos, info) in cats.iter().enumerate() {
        let position = pos + 1;
        if let Some((_, items)) = sectors
            .iter_mut()
            .find(|(sector, _)| *sector == info.sector)
        {
            items.push((position, info));
        } else {
            sectors.push((info.sector, vec![(position, info)]));
        }
    }
    for (sector, items) in sectors {
        // A single category often arrives with the same name as its sector.
        let redundant = items.len() == 1
            && sector.trim().eq_ignore_ascii_case(items[0].1.name.trim());
        if !sector.trim().is_empty() && !redundant {
            list = list.child(
                row().w_full().pl(8.0).pt(4.0).child(
                    text(sector)
                        .font(theme::CAPTION)
                        .color(t.text_secondary)
                        .truncate()
                        .help_when_truncated(sector),
                ),
            );
        }
        for (position, info) in items {
            let selected = s.category == position;
            let count = count_for(info);
            list = list.child(category_row(
                format!("explore-cat-{position}"),
                info.name.to_string(),
                count,
                selected,
                t,
                move |state: &mut State| {
                    state.category = position;
                },
            ));
        }
    }

    col()
        .key("explore-filter-cats")
        .w_full()
        .gap(4.0)
        .child(list)
}

fn category_row(
    key: String,
    name: String,
    count: usize,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let aria = format!("{name}, {}", product_count_label(count));
    interactive(
        selectable_base(key, aria, selected, t, on_press)
            .child(
                text(name.clone())
                    .help_when_truncated(name)
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.accent_text } else { t.text })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(count.to_string())
                    .font(theme::CHIP_SUB)
                    .color(if selected {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }),
            ),
    )
}

fn businesses_group(s: &State, t: &Tokens, businesses: &[(usize, f32)]) -> El {
    let mut input = row()
        .key("explore-biz-search")
        .w_full()
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.focus)
        .focus_within_ring_except("explore-biz-clear")
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 14.0).color(t.text_secondary))
        .child(
            text_input(&s.explore_biz_query, theme::TAB_LABEL)
                .key("explore-biz-query")
                .label("Buscar negocio")
                .placeholder("Buscar negocio…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(32.0)
                .on_input_change(|_: &mut State, tx: &mut Tx| {
                    tx.scroll_to_instant("explore-biz", 0.0, 0.0);
                })
                .on_edit(|state: &mut State| &mut state.explore_biz_query),
        );
    if !s.explore_biz_query.text.is_empty() {
        input = input.child(interactive(
            el().key("explore-biz-clear")
                .role("button")
                .label("Limpiar búsqueda de negocios")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .size(32.0, 32.0)
                .radius(ui::CONTROL_RADIUS)
                .center()
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State, tx: &mut Tx| {
                    state.explore_biz_query.replace_text("");
                    tx.focus("explore-biz-query", false);
                    tx.scroll_to_instant("explore-biz", 0.0, 0.0);
                })
                .child(icon(&X_ICON, 14.0).color(t.text_secondary)),
        ));
    }

    let chosen = s
        .business_filter
        .filter(|idx| catalog::businesses().get(*idx).is_some());
    let list_h = if chosen.is_some() {
        BIZ_OPEN_LIST_H
    } else {
        BIZ_LIST_H
    };
    let all_selected = s.business_filter.is_none();

    let mut list = col()
        .key("explore-biz")
        .w_full()
        .max_h(list_h)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .gap(2.0)
        .child(interactive(
            selectable_base(
                "explore-biz-all".to_string(),
                "Todos los negocios".to_string(),
                all_selected,
                t,
                |state: &mut State| {
                    state.business_filter = None;
                },
            )
            .child(
                text("Todos")
                    .font(theme::TAB_LABEL)
                    .color(if all_selected { t.accent_text } else { t.text })
                    .grow(1.0),
            )
            .child(
                text(businesses.len().to_string())
                    .font(theme::CHIP_SUB)
                    .color(if all_selected {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }),
            ),
        ));

    for &(idx, distance) in businesses.iter().take(BIZ_LIMIT) {
        let Some(business) = catalog::businesses().get(idx) else {
            continue;
        };
        let selected = s.business_filter == Some(idx);
        let name = business.name;
        let distance_label = format_distance(distance);
        list = list.child(interactive(
            selectable_base(
                format!("explore-biz-{idx}"),
                format!("{name}, {distance_label}"),
                selected,
                t,
                move |state: &mut State| {
                    if state.business_filter == Some(idx) {
                        state.business_filter = None;
                    } else {
                        state.business_filter = Some(idx);
                    }
                },
            )
            .child(
                text(name)
                    .help_when_truncated(name)
                    .font(theme::TAB_LABEL)
                    .color(if selected { t.accent_text } else { t.text })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(distance_label)
                    .font(theme::CHIP_SUB)
                    .color(if selected {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }),
            ),
        ));
    }
    if businesses.is_empty() {
        list = list.child(
            row().w_full().pl(8.0).py(4.0).child(
                text("Sin negocios que coincidan.")
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            ),
        );
    } else if businesses.len() > BIZ_LIMIT {
        list = list.child(
            row().w_full().pl(8.0).py(4.0).child(
                text(format!(
                    "Mostrando {BIZ_LIMIT} de {}. Escribe para filtrar.",
                    businesses.len()
                ))
                .font(theme::CHIP_SUB)
                .color(t.text_secondary),
            ),
        );
    }

    let mut group = col()
        .key("explore-filter-biz")
        .w_full()
        .gap(4.0)
        .child(input);
    if let Some(idx) = chosen {
        group = group.child(open_storefront_button(idx, t));
    }
    group.child(list)
}

fn open_storefront_button(idx: usize, t: &Tokens) -> El {
    interactive(
        row()
            .key("explore-open-storefront")
            .role("button")
            .label("Abrir tienda")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .h(32.0)
            .radius(16.0)
            .center_y()
            .justify_center()
            .gap(6.0)
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(move |state: &mut State| {
                state.open_storefront(idx);
            })
            .child(icon(&STORE_ICON, 13.0).color(t.on_accent))
            .child(
                text("Abrir tienda")
                    .font(theme::TAB_LABEL)
                    .color(t.on_accent),
            ),
    )
}

fn price_group(price_band: usize, t: &Tokens) -> El {
    let low = home::format_price(2000);
    let high = home::format_price(5000);
    let labels = [
        ("Todos".to_owned(), "Todos los precios".to_owned()),
        (format!("< {low}"), format!("Menos de {low}")),
        (format!("{low}–{high}"), format!("{low} a {high}")),
        (format!("> {high}"), format!("Más de {high}")),
    ];
    let mut rows = col().w_full().gap(4.0);
    for pair in [(0usize, 1usize), (2, 3)] {
        let mut line = row().w_full().gap(4.0);
        for idx in [pair.0, pair.1] {
            let selected = price_band == idx;
            line = line.child(
                filter_pill(
                    format!("explore-price-{idx}"),
                    labels[idx].0.clone(),
                    labels[idx].1.clone(),
                    selected,
                    t,
                    move |state: &mut State| {
                        state.explore_price = idx;
                    },
                )
                .grow(1.0),
            );
        }
        rows = rows.child(line);
    }

    col()
        .key("explore-filter-price")
        .w_full()
        .gap(4.0)
        .child(rows)
}

fn distance_group(distance_band: usize, t: &Tokens) -> El {
    let mut line = row().w_full().gap(4.0);
    for (idx, label) in ["Todas", "≤ 1 km", "≤ 3 km"].into_iter().enumerate() {
        let selected = distance_band == idx;
        line = line.child(
            filter_pill(
                format!("explore-distance-{idx}"),
                label.to_owned(),
                DISTANCE_LABELS[idx].to_owned(),
                selected,
                t,
                move |state: &mut State| {
                    state.explore_distance = idx;
                },
            )
            .grow(1.0),
        );
    }

    col()
        .key("explore-filter-distance")
        .w_full()
        .gap(4.0)
        .child(line)
}

fn sort_group(s: &State, sort: usize, t: &Tokens) -> El {
    let sort_control = col()
        .key("explore-sort")
        .w_full()
        .gap(4.0)
        .child(row().w_full().child(sort_pill(0, sort, t)))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(sort_pill(1, sort, t))
                .child(sort_pill(2, sort, t)),
        )
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(if location::user_point(s).is_some() {
                    sort_pill(3, sort, t)
                } else {
                    sort_pill(3, sort, t)
                        .disabled(true)
                        .help("Elige una ubicación para ordenar por distancia")
                })
                .child(sort_pill(4, sort, t)),
        );

    col()
        .key("explore-filter-sort")
        .w_full()
        .gap(4.0)
        .child(sort_control)
}

fn sort_pill(idx: usize, sort: usize, t: &Tokens) -> El {
    filter_pill(
        format!("explore-sort-{idx}"),
        SORT_LABELS[idx].to_string(),
        match idx {
            1 => "Precio de menor a mayor",
            2 => "Precio de mayor a menor",
            _ => SORT_LABELS[idx],
        }
        .to_owned(),
        sort == idx,
        t,
        move |state: &mut State| {
            state.sort = idx;
        },
    )
    .grow(1.0)
}

/// Shared equal-width selectable pill used by price, distance and sort groups.
fn filter_pill(
    key: String,
    label: String,
    description: String,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(description.clone())
            .help(description)
            .checked(selected)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(4.0)
            .radius(14.0)
            .center_y()
            .justify_center()
            .fill(if selected { t.accent_soft } else { t.panel })
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(if selected {
                t.accent_soft
            } else {
                t.control_strong
            })
            .press(t.press)
            .on_press(change_filter(on_press))
            .child(
                text(label)
                    .font(theme::CHIP_SUB)
                    .color(if selected {
                        t.accent_text
                    } else {
                        t.text
                    })
                    .truncate(),
            ),
    )
}

/// Base row for the filter column's full-width selectable rows: 32 px tall,
/// 2 px accent indicator, `accent_soft` selected state and SNAPPY focus.
fn selectable_base(
    key: String,
    aria: String,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(aria)
        .checked(selected)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.focus)
        .w_full()
        .h(32.0)
        .pl(8.0)
        .pr(8.0)
        .radius(8.0)
        .center_y()
        .gap(6.0)
        .fill(if selected {
            t.accent_soft
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if selected {
                t.panel_border
            } else {
                Color::TRANSPARENT
            },
        )
        .border_layout()
        .hover(t.hover)
        .press(t.press)
        .on_press(change_filter(on_press))
        .child(el().w(2.0).h(14.0).radius(1.0).fill(if selected {
            t.accent
        } else {
            Color::TRANSPARENT
        }))
}

fn filters_toggle(open: bool, narrow: bool, active_count: usize, t: &Tokens) -> El {
    let (title, label) = match (open, narrow) {
        (true, true) => ("Ver resultados".to_owned(), "Ver resultados"),
        (true, false) => ("Filtros".to_owned(), "Ocultar filtros"),
        (false, _) if active_count > 0 => (format!("Filtros ({active_count})"), "Mostrar filtros"),
        (false, _) => ("Filtros".to_owned(), "Mostrar filtros"),
    };
    interactive(
        row()
            .key("explore-filters-toggle")
            .role("button")
            .label(label)
            .help(label)
            .checked(open)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(40.0)
            .px(12.0)
            .gap(6.0)
            .radius(ui::CONTROL_RADIUS)
            .center_y()
            .fill(if open { t.accent_soft } else { t.control })
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.explore_filters_open = !open;
                state.disclosure.narrow_filters = narrow && !open;
            })
            .child(icon(&FILTER_ICON, 14.0).color(if open {
                t.accent_text
            } else {
                t.text_secondary
            }))
            .child(text(title).font(theme::TAB_LABEL).color(if open {
                t.accent_text
            } else {
                t.text
            })),
    )
}

fn active_filters_row(
    s: &State,
    t: &Tokens,
    cats: &'static [index::CategoryInfo],
    price_band: usize,
    distance_band: usize,
    sort: usize,
    show_clear: bool,
) -> El {
    let mut chips = row()
        .key("explore-active-filters")
        .grow(1.0)
        .min_w(0.0)
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_edge_fade(10.0)
        .gap(6.0);

    let trimmed = s.search.text.trim();
    if !trimmed.is_empty() {
        chips = chips.child(active_chip(
            "explore-search-chip",
            format!("Buscando: {trimmed}"),
            t,
            |state: &mut State| {
                state.search.replace_text("");
            },
        ));
    }
    if s.category != 0 {
        if let Some(info) = cats.get(s.category - 1) {
            chips = chips.child(active_chip(
                "explore-active-cat",
                format!("Categoría: {}", info.name),
                t,
                |state: &mut State| {
                    state.category = 0;
                },
            ));
        }
    }
    if let Some(business) = s
        .business_filter
        .and_then(|idx| catalog::businesses().get(idx))
    {
        chips = chips.child(active_chip(
            "explore-active-biz",
            format!("Negocio: {}", business.name),
            t,
            |state: &mut State| {
                state.business_filter = None;
            },
        ));
    }
    if price_band != 0 {
        let label = match price_band {
            1 => format!("Precio: menos de {}", home::format_price(2000)),
            2 => format!(
                "Precio: {} a {}",
                home::format_price(2000),
                home::format_price(5000)
            ),
            _ => format!("Precio: más de {}", home::format_price(5000)),
        };
        chips = chips.child(active_chip(
            "explore-active-price",
            label,
            t,
            |state: &mut State| {
                state.explore_price = 0;
            },
        ));
    }
    if distance_band != 0 {
        let label = if distance_band == 1 {
            "Distancia: hasta 1 km"
        } else {
            "Distancia: hasta 3 km"
        };
        chips = chips.child(active_chip(
            "explore-active-distance",
            label.to_string(),
            t,
            |state: &mut State| {
                state.explore_distance = 0;
            },
        ));
    }
    if s.only_favorites {
        chips = chips.child(active_chip(
            "explore-active-fav",
            "Solo favoritos".to_string(),
            t,
            |state: &mut State| {
                state.only_favorites = false;
            },
        ));
    }
    if sort != 0 {
        chips = chips.child(active_chip(
            "explore-active-sort",
            format!("Orden: {}", SORT_LABELS[sort]),
            t,
            |state: &mut State| {
                state.sort = 0;
            },
        ));
    }

    // Keep reset reachable even if a long business name fills the chip rail.
    let mut strip = row().w_full().center_y().gap(8.0).child(chips);
    if show_clear {
        strip = strip.child(ui::button_tx(
            "explore-clear-active",
            "Limpiar todo",
            None,
            ButtonTone::Secondary,
            ButtonSize::Compact,
            None,
            t,
            change_filter(clear_filters),
        ));
    }
    strip
}

fn active_chip(
    key: &'static str,
    label: String,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(format!("Quitar filtro: {label}"))
            .help(format!("Quitar filtro: {label}"))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(10.0)
            .gap(4.0)
            .radius(14.0)
            .center_y()
            .fill(t.accent_soft)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(change_filter(on_press))
            .child(
                text(label)
                    .font(theme::CHIP_SUB)
                    .color(t.accent_text)
                    .truncate()
                    .max_w(220.0),
            )
            .child(icon(&X_ICON, 11.0).color(t.accent_text)),
    )
}

fn results_pane(s: &State, t: &Tokens, matches: Rc<Matches>, width: f32) -> El {
    let visible = &matches.visible;
    let results = col()
        .key("explore-results")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .gap(10.0);
    let mut scroller = col()
        .key("explore-results-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .gap(10.0);

    if visible.is_empty() {
        scroller = scroller.child(empty_state(s, t));
        return results.child(scroller);
    }

    let limit = s.explore_limit.max(1);
    let shown = visible.len().min(limit);
    let keys = matches.clone();
    let tiles = matches.clone();
    let tokens = *t;
    let list = s.disclosure.explore_list;
    let (minimum, height) = if list {
        (ROW_MIN_W, ROW_H)
    } else {
        (marketplace_ui::PRODUCT_CARD_W, marketplace_ui::PRODUCT_CARD_H)
    };
    let stride = height + GRID_GAP;
    let grid = col()
        .key("explore-grid")
        .w_full()
        .gap(GRID_GAP)
        .virtual_grid(
            shown,
            (ui::grid_width(width, minimum), height),
            move |_: &State, i| format!("explore-product-{}", keys.visible[i].0).into(),
            move |state: &State, i| {
                let idx = tiles.visible[i].0;
                let product = &catalog::products()[idx];
                if list {
                    product_row(state, idx, product, &tokens)
                } else {
                    marketplace_ui::product_card(
                        state,
                        idx,
                        product,
                        &tokens,
                        ProductCardOptions::grid("explore-product"),
                    )
                }
            },
        )
        .virtual_overscan(2.0 * stride, stride);
    scroller = scroller.child(grid);

    let total = visible.len();
    if total > shown {
        let next = (total - shown).min(PAGE_SIZE);
        let footer = row()
            .key("explore-footer")
            .w_full()
            .center_y()
            .justify_center()
            .gap(12.0)
            .child(ui::count_text(format!("{shown} de {total}"), t))
            .child(
                ui::button(
                    "explore-more",
                    "Cargar más",
                    None,
                    ButtonTone::Secondary,
                    ButtonSize::Compact,
                    None,
                    t,
                    |state| state.explore_limit = state.explore_limit.saturating_add(PAGE_SIZE),
                )
                .label(format!("Cargar {} más", product_count_label(next))),
            );
        results.child(scroller).child(footer)
    } else {
        results.child(scroller)
    }
}

fn product_row(s: &State, idx: usize, p: &catalog::Product, t: &Tokens) -> El {
    let price = home::format_price(p.price);
    let photo = s.photos.as_ref().and_then(|photos| photos.product(idx));
    let caption = marketplace_ui::product_caption(p, true);
    let options = marketplace_ui::options_label(p);
    let thumb = el()
        .key("thumb")
        .size(THUMB, THUMB)
        .radius(ui::CONTROL_RADIUS)
        .clip_rounded(ui::CONTROL_RADIUS)
        .fill(t.control_strong)
        .child(home::image_el(photo.as_ref(), t));

    let mut bottom = row()
        .key("explore-meta-bottom")
        .w_full()
        .gap(8.0)
        .center_y()
        .justify_between()
        .child(text(price.clone()).font(theme::PRICE).color(t.text));
    let mut label = format!("{} — {} — {}", p.name, p.business, price);
    if let Some(options) = options {
        label.push_str(&format!(" — {options}"));
        bottom = bottom.child(ui::count_text(options, t).shrink().truncate());
    }
    let meta = col()
        .key("explore-meta")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .justify_center()
        .gap(2.0)
        .child(
            text(p.name)
                .font(theme::CARD_TITLE)
                .color(t.text)
                .wrap()
                .max_lines(2)
                .help_when_truncated(p.name),
        )
        .child(
            ui::count_text(caption.clone(), t)
                .key("explore-meta-top")
                .truncate()
                .help_when_truncated(caption),
        )
        .child(bottom);

    interactive(
        row()
            .key(format!("explore-product-{idx}"))
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .min_w(0.0)
            .h(ROW_H)
            .py(6.0)
            .px(10.0)
            .gap(10.0)
            .radius(ui::CARD_RADIUS)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .clip_rounded(ui::CARD_RADIUS)
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(move |state: &mut State| {
                state.open_product(idx);
            })
            .child(thumb)
            .child(meta),
    )
}

fn empty_state(s: &State, t: &Tokens) -> El {
    let (glyph, title, hint) = if s.only_favorites && s.favorites.is_empty() {
        (&HEART_ICON, "Sin favoritos todavía", "Usa el corazón para guardar productos.")
    } else {
        (&SEARCH_ICON, "Sin resultados", "Ajusta la búsqueda o quita un filtro.")
    };
    let clear = ui::button_tx(
        "explore-clear",
        "Limpiar filtros",
        None,
        ButtonTone::Secondary,
        ButtonSize::Compact,
        None,
        t,
        change_filter(clear_filters),
    );
    ui::empty_block("explore-empty", glyph, title, hint, Some(clear), t)
}

fn price_matches(band: usize, price: i64) -> bool {
    match band {
        1 => price < 2000,
        2 => (2000..=5000).contains(&price),
        3 => price > 5000,
        _ => true,
    }
}

fn distance_matches(band: usize, km: f32) -> bool {
    match band {
        1 => km <= 1.0,
        2 => km <= 3.0,
        _ => true,
    }
}

fn product_count_label(count: usize) -> String {
    match count {
        1 => "1 producto".to_string(),
        n => format!("{n} productos"),
    }
}

fn format_distance(km: f32) -> String {
    if km.is_finite() {
        format!("{km:.1} km").replace('.', ",")
    } else {
        "—".to_string()
    }
}

/// Restores every browsing control to its neutral state and the first page.
fn clear_filters(state: &mut State) {
    state.search.replace_text("");
    state.category = 0;
    state.business_filter = None;
    state.sort = 0;
    state.only_favorites = false;
    state.explore_price = 0;
    state.explore_distance = 0;
    state.explore_biz_query.replace_text("");
}
