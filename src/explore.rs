//! Explorar — scale-ready Cliente browsing workspace.
//!
//! A fixed header (heading, real result count, filter toggle and removable
//! active-filter chips) sits above a two-column body: a collapsible filter
//! column (search, hierarchical categories, searchable distance-sorted
//! businesses, price and distance bands, sort control and the favorites
//! toggle) beside a responsive results grid. Every filter is applied on the
//! shared catalog index (`src/index.rs`) before elements are built, the grid
//! renders one bounded page at a time and grows through "Cargar más".
//!
//! Filter state lives in `State` (`search`, `category`, `business_filter`,
//! `sort`, `only_favorites`, `explore_price`, `explore_distance`,
//! `explore_biz_query`, `explore_limit`, `explore_filters_open`).

use std::collections::{HashMap, HashSet};

use rune::{
    Align, Color, El, ScrollSpec, SurfaceFit, col, el, icon, row, text, text_input,
};

use crate::State;
use crate::catalog;
use crate::home;
use crate::icons::{FILTER_ICON, HEART_ICON, SEARCH_ICON, STORE_ICON, X_ICON};
use crate::index;
use crate::location;
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

const FILTER_COL_W: f32 = 236.0;
const CARD_MIN_W: f32 = 300.0;
const CARD_H: f32 = 92.0;
const THUMB: f32 = 64.0;
const PAGE_SIZE: usize = 24;
/// Bounded category list viewport: Todas + sector heading + first categories.
const CAT_LIST_H: f32 = 94.0;
/// Bounded business list viewport when no storefront action is shown.
const BIZ_LIST_H: f32 = 132.0;
/// Bounded business list viewport while "Abrir tienda" occupies the gap.
const BIZ_OPEN_LIST_H: f32 = 122.0;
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
    let filters_dirty = result_filters_active || sort_active;
    let active_control_count = query_active as usize
        + (s.category != 0) as usize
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

    let narrow = width < FILTER_COL_W + CARD_MIN_W + 12.0;
    let open = s.explore_filters_open && (!narrow || s.disclosure.narrow_filters);
    let header = row()
        .key("explore-header")
        .w_full()
        .flex_wrap()
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(home::section_heading("CATÁLOGO COMPLETO", "Explorar", t))
        .child(
            row()
                .key("explore-header-meta")
                .center_y()
                .gap(8.0)
                .child(home::count_pill(count_label, t))
                .child(filters_toggle(open, narrow, active_control_count, t)),
        );

    let mut content = col()
        .key("explore-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .gap(12.0)
        .child(header);
    if filters_dirty {
        content = content.child(active_filters_row(
            s,
            t,
            cats,
            price_band,
            distance_band,
            sort,
        ));
    }

    let mut body = row()
        .key("explore-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0);
    if open {
        body = body.child(filter_column(
            s,
            t,
            cats,
            query_counts.as_ref(),
            *matched_query_total,
            businesses,
            price_band,
            distance_band,
            sort,
        ));
    }
    if !narrow || !open {
        let remaining = if open {
            width - FILTER_COL_W - 12.0
        } else {
            width
        };
        body = body.child(results_pane(s, t, matches.clone(), remaining));
    }
    content = content.child(body);

    panel_shell("panel-left", t).child(content)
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
                state.explore_limit = PAGE_SIZE;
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
        .child(search_field(s, t))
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
        .w(FILTER_COL_W)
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

fn search_field(s: &State, t: &Tokens) -> El {
    let mut field = row()
        .key("explore-search")
        .w_full()
        .h(40.0)
        .radius(crate::ui::CONTROL_RADIUS)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .focus_within_ring(1.5, 0.0, t.focus)
        .focus_within_ring_except("explore-search-clear")
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(icon(&SEARCH_ICON, 14.0).color(t.text_secondary))
        .child(
            text_input(&s.search, theme::TAB_LABEL)
                .key("explore-search-input")
                .label("Buscar productos o negocios")
                .placeholder("Buscar en el catálogo…", t.text_secondary)
                .color(t.text)
                .align_y(Align::Center)
                .grow(1.0)
                .shrink()
                .h(32.0)
                .on_submit(|state: &mut State, _tx: &mut rune::Tx| {
                    state.explore_limit = PAGE_SIZE;
                })
                .on_edit(|state: &mut State| &mut state.search),
        );
    if !s.search.text.trim().is_empty() {
        field = field.child(interactive(
            el().key("explore-search-clear")
                .role("button")
                .label("Limpiar búsqueda")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .size(22.0, 22.0)
                .radius(11.0)
                .center()
                .fill(t.control_strong)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| {
                    state.search.replace_text("");
                    state.explore_limit = PAGE_SIZE;
                })
                .child(icon(&X_ICON, 11.0).color(t.text_secondary)),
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
                    state.explore_limit = PAGE_SIZE;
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
        list = list.child(
            row().w_full().pt(4.0).child(
                text(sector)
                    .font(theme::CAPTION)
                    .color(t.text_secondary)
                    .truncate()
                    .help_when_truncated(sector),
            ),
        );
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
                    state.business_filter = None;
                    state.explore_limit = PAGE_SIZE;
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
                text(name)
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
                .on_edit(|state: &mut State| &mut state.explore_biz_query),
        );
    if !s.explore_biz_query.text.trim().is_empty() {
        input = input.child(interactive(
            el().key("explore-biz-clear")
                .role("button")
                .label("Limpiar búsqueda de negocios")
                .help("Limpiar búsqueda")
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .size(22.0, 22.0)
                .radius(11.0)
                .center()
                .fill(t.control_strong)
                .hover(t.hover)
                .press(t.press)
                .on_press(|state: &mut State| state.explore_biz_query.replace_text(""))
                .child(icon(&X_ICON, 11.0).color(t.text_secondary)),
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
                    state.explore_limit = PAGE_SIZE;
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
        let availability = business.availability_label();
        let distance_label = format_distance(distance);
        let has_status = business.is_open.is_some();
        let mut row_el = selectable_base(
            format!("explore-biz-{idx}"),
            match availability {
                Some(status) => format!("{name}, {status}, {distance_label}"),
                None => format!("{name}, {distance_label}"),
            },
            selected,
            t,
            move |state: &mut State| {
                if state.business_filter == Some(idx) {
                    state.business_filter = None;
                } else {
                    state.business_filter = Some(idx);
                    state.category = 0;
                    state.search.replace_text("");
                }
                state.explore_limit = PAGE_SIZE;
            },
        )
        .h(if has_status { 44.0 } else { 32.0 });
        let mut label = col().grow(1.0).min_w(0.0).gap(1.0).child(
            text(name)
                .font(theme::TAB_LABEL)
                .color(if selected { t.accent_text } else { t.text })
                .truncate(),
        );
        if let Some(open) = business.is_open {
            label = label.child(
                row()
                    .key(format!("explore-biz-status-{idx}"))
                    .center_y()
                    .gap(4.0)
                    .child(
                        el()
                            .size(6.0, 6.0)
                            .radius(3.0)
                            .fill(if open { t.success } else { t.text_secondary }),
                    )
                    .child(
                        text(if open { "Abierto" } else { "Cerrado" })
                            .font(theme::CHIP_SUB)
                            .color(if selected { t.accent_text } else { t.text_secondary }),
                    ),
            );
        }
        row_el = row_el.child(label).child(
            text(distance_label)
                .font(theme::CHIP_SUB)
                .color(if selected {
                    t.accent_text
                } else {
                    t.text_secondary
                }),
        );
        list = list.child(interactive(row_el));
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
    let labels = [
        "Todos".to_string(),
        format!("Menos de {}", home::format_price(2000)),
        format!(
            "{} a {}",
            home::format_price(2000),
            home::format_price(5000)
        ),
        format!("Más de {}", home::format_price(5000)),
    ];
    let mut rows = col().w_full().gap(4.0);
    for pair in [(0usize, 1usize), (2, 3)] {
        let mut line = row().w_full().gap(4.0);
        for idx in [pair.0, pair.1] {
            let selected = price_band == idx;
            line = line.child(
                filter_pill(
                    format!("explore-price-{idx}"),
                    labels[idx].clone(),
                    selected,
                    t,
                    move |state: &mut State| {
                        state.explore_price = idx;
                        state.explore_limit = PAGE_SIZE;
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
    for (idx, label) in DISTANCE_LABELS.iter().enumerate() {
        let selected = distance_band == idx;
        line = line.child(
            filter_pill(
                format!("explore-distance-{idx}"),
                (*label).to_string(),
                selected,
                t,
                move |state: &mut State| {
                    state.explore_distance = idx;
                    state.explore_limit = PAGE_SIZE;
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
        .child(
            row()
                .w_full()
                .gap(4.0)
                .child(sort_pill(0, sort, t))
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
        sort == idx,
        t,
        move |state: &mut State| {
            state.sort = idx;
            state.explore_limit = PAGE_SIZE;
        },
    )
    .grow(1.0)
}

/// Shared equal-width selectable pill used by price, distance and sort groups.
fn filter_pill(
    key: String,
    label: String,
    selected: bool,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label.clone())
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
            .on_press(on_press)
            .child(
                text(label)
                    .font(theme::CHIP_SUB)
                    .color(if selected {
                        t.accent_text
                    } else {
                        t.text_secondary
                    })
                    .truncate(),
            ),
    )
}

/// Base row for the filter column's full-width selectable rows: 28 px tall,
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
        .on_press(on_press)
        .child(el().w(2.0).h(14.0).radius(1.0).fill(if selected {
            t.accent
        } else {
            Color::TRANSPARENT
        }))
}

fn filters_toggle(open: bool, narrow: bool, active_count: usize, t: &Tokens) -> El {
    let mut toggle = interactive(
        row()
            .key("explore-filters-toggle")
            .role("button")
            .label(if open {
                "Ocultar filtros"
            } else {
                "Mostrar filtros"
            })
            .checked(open)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(10.0)
            .gap(6.0)
            .radius(14.0)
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
            .child(icon(&FILTER_ICON, 13.0).color(if open {
                t.accent_text
            } else {
                t.text_secondary
            }))
            .child(text("Filtros").font(theme::TAB_LABEL).color(if open {
                t.accent_text
            } else {
                t.text
            })),
    );
    if !open && active_count > 0 {
        toggle = toggle.child(
            row()
                .h(18.0)
                .min_w(18.0)
                .px(5.0)
                .radius(9.0)
                .center_y()
                .justify_center()
                .fill(t.accent)
                .child(
                    text(active_count.to_string())
                        .font(theme::CHIP_SUB)
                        .color(t.on_accent),
                ),
        );
    }
    toggle
}

fn active_filters_row(
    s: &State,
    t: &Tokens,
    cats: &'static [index::CategoryInfo],
    price_band: usize,
    distance_band: usize,
    sort: usize,
) -> El {
    let mut chips = row()
        .key("explore-active-filters")
        .w_full()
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
                state.explore_limit = PAGE_SIZE;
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
                    state.explore_limit = PAGE_SIZE;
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
                state.explore_limit = PAGE_SIZE;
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
                state.explore_limit = PAGE_SIZE;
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
                state.explore_limit = PAGE_SIZE;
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
                state.explore_limit = PAGE_SIZE;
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
                state.explore_limit = PAGE_SIZE;
            },
        ));
    }

    chips.child(interactive(
        row()
            .key("explore-clear-active")
            .role("button")
            .label("Limpiar filtros")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(32.0)
            .px(10.0)
            .gap(4.0)
            .radius(14.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(clear_filters)
            .child(text("Limpiar filtros").font(theme::CHIP_SUB).color(t.text))
            .child(icon(&X_ICON, 11.0).color(t.text_secondary)),
    ))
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
            .on_press(on_press)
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
    let mut results = col()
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
        scroller = scroller.child(empty_state(t));
        return results.child(scroller);
    }

    let limit = s.explore_limit.max(1);
    let shown = visible.len().min(limit);
    let keys = matches.clone();
    let tiles = matches.clone();
    let tokens = *t;
    let grid = col()
        .key("explore-grid")
        .w_full()
        .gap(12.0)
        .virtual_grid(
            shown,
            (crate::ui::grid_width(width, CARD_MIN_W), CARD_H),
            move |_: &State, i| format!("explore-product-{}", keys.visible[i].0).into(),
            move |state: &State, i| {
                let idx = tiles.visible[i].0;
                product_row(state, idx, &catalog::products()[idx], &tokens)
            },
        )
        .virtual_overscan(204.0, 102.0);
    scroller = scroller.child(grid);

    let total = visible.len();
    if total > shown {
        let footer = row()
            .key("explore-footer")
            .w_full()
            .justify_center()
            .child(more_button(t));
        results.child(scroller).child(footer)
    } else {
        results.child(scroller)
    }
}

fn more_button(t: &Tokens) -> El {
    interactive(
        row()
            .key("explore-more")
            .role("button")
            .label(format!("Cargar {PAGE_SIZE} productos más"))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .h(34.0)
            .px(14.0)
            .gap(6.0)
            .radius(17.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .hover_fill(t.control_strong)
            .press(t.press)
            .on_press(|state: &mut State| {
                state.explore_limit = state.explore_limit.saturating_add(PAGE_SIZE);
            })
            .child(text("Cargar más").font(theme::TAB_LABEL).color(t.text)),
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

    let meta_line = if option_count > 0 {
        format!("{} · {option_count} opciones", p.category)
    } else {
        p.category.to_string()
    };
    let top = row()
        .key("explore-meta-top")
        .w_full()
        .center_y()
        .gap(6.0)
        .child(
            text(meta_line)
                .font(theme::CAPTION)
                .color(t.text_secondary)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );

    let meta = col()
        .key("explore-meta")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .justify_center()
        .gap(1.0)
        .child(top.hidden(option_count == 0 && p.category.eq_ignore_ascii_case(p.name)))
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
            .press_on_return()
            .focus_ring(2.0, 2.0, t.focus)
            .w_full()
            .min_w(0.0)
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
                state.open_product(idx);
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
            text("Ajusta la búsqueda o quita un filtro.")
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
                .press_on_return()
                .focus_ring(2.0, 2.0, t.focus)
                .h(36.0)
                .px(16.0)
                .gap(6.0)
                .radius(18.0)
                .center_y()
                .fill(t.accent_soft)
                .border(1.0, t.panel_border)
                .border_layout()
                .hover(t.hover)
                .hover_fill(t.control_strong)
                .press(t.press)
                .on_press(clear_filters)
                .child(icon(&X_ICON, 12.0).color(t.accent_text))
                .child(
                    text("Limpiar filtros")
                        .font(theme::TAB_LABEL)
                        .color(t.accent_text),
                ),
        ))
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
    state.explore_limit = PAGE_SIZE;
}
