//! Explorar — scale-ready Cliente browsing workspace.
//!
//! Search stays in the header even when filters are hidden. Photo cards and
//! compact rows share a single filtered result set, virtual grid and page limit.
//! In split view the filter panel can temporarily replace the results.
//!
//! Filter state lives in `State` (`search`, `category`, `business_filter`,
//! `sort`, `only_favorites`, `explore_price`, `explore_distance`,
//! `explore_biz_query`, `explore_limit`, `explore_filters_open`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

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
const FILTER_BREAKPOINT: f32 = FILTER_COL_W + ROW_MIN_W + GRID_GAP;
const ROW_H: f32 = 92.0;
const THUMB: f32 = 64.0;
pub(crate) const PAGE_SIZE: usize = 24;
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

/// A single entry per surface. Scrolling, opening a dialog or changing
/// appearance can reuse the result without retaining a history of queries.
#[derive(PartialEq)]
pub(crate) struct Query {
    revision: u64,
    term: String,
    storefront: (Option<usize>, usize, String),
    category: usize,
    business: Option<usize>,
    sort: usize,
    price: usize,
    distance: usize,
    origin: Option<(f32, f32)>,
    favorites: Option<Vec<usize>>,
}

/// Typing in the business picker must not invalidate ranked product results.
#[derive(PartialEq)]
struct Lookup {
    revision: u64,
    term: String,
    origin: Option<(f32, f32)>,
}

impl Lookup {
    fn new(s: &State, term: &str) -> Self {
        Self {
            revision: catalog::revision(),
            term: term.trim().to_owned(),
            origin: location::user_point(s),
        }
    }
}

pub(crate) struct Cached<T, K = Query>(RefCell<Option<(K, Rc<T>)>>);

impl<T, K> Default for Cached<T, K> {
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
            category: s.category,
            business: s.business_filter,
            sort: s.sort,
            price: s.explore_price,
            distance: s.explore_distance,
            origin: location::user_point(s),
            favorites: s.only_favorites.then(|| s.favorites.clone()),
        };
        self.get_by(key, compute)
    }
}

impl<T, K: PartialEq> Cached<T, K> {
    fn get_by(&self, key: K, compute: impl FnOnce() -> T) -> Rc<T> {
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
    ranked: Cached<Vec<usize>, Lookup>,
    picker: Cached<BusinessList, Lookup>,
    pub(crate) hero: Cached<[home::HeroSlide; home::HERO_SLIDES]>,
    pub(crate) nearby: Cached<Vec<(usize, &'static catalog::Business, f32)>>,
    pub(crate) storefront: Cached<crate::storefront::Listing>,
    products: Cached<Matches>,
}

impl ResultsCache {
    /// Unfiltered home search hits, also reused by Explore across filter edits.
    pub fn home(&self, s: &State, find: impl FnOnce() -> Vec<usize>) -> Rc<Vec<usize>> {
        self.ranked.get_by(Lookup::new(s, &s.search.text), find)
    }

    pub(crate) fn products(&self, s: &State) -> Rc<Matches> {
        self.products.get(s, || collect_results(s))
    }

    fn businesses(&self, s: &State) -> Rc<BusinessList> {
        self.picker.get_by(Lookup::new(s, &s.explore_biz_query.text), || {
            collect_businesses(s)
        })
    }
}

#[derive(Default)]
struct CategoryCounts {
    total: usize,
    by_name: HashMap<&'static str, index::CategoryInfo>,
}

pub(crate) struct Matches {
    pub(crate) visible: Vec<(usize, f32)>,
    /// Before applying any product filters, for recovery from an empty search.
    query_count: usize,
    category_counts: Option<CategoryCounts>,
}

impl Matches {
    pub(crate) fn category_total(&self) -> usize {
        self.category_counts
            .as_ref()
            .map_or_else(|| index::categories().len(), |counts| counts.by_name.len())
    }

    /// The home thumbnail and count should describe the same available items.
    pub(crate) fn category(&self, info: &index::CategoryInfo) -> Option<index::CategoryInfo> {
        match &self.category_counts {
            Some(counts) => counts.by_name.get(info.name).copied(),
            None => Some(*info),
        }
    }

    pub(crate) fn count_label(&self, s: &State) -> String {
        let count = self.visible.len();
        if has_product_filters(s) || !s.search.text.trim().is_empty() {
            format!("{count} de {}", product_count_label(catalog::products().len()))
        } else {
            product_count_label(count)
        }
    }
}

pub(crate) fn has_product_filters(s: &State) -> bool {
    s.category != 0
        || s.business_filter.is_some()
        || s.explore_price != 0
        || s.explore_distance != 0
        || s.only_favorites
}

fn collect_results(s: &State) -> Matches {
    let products = catalog::products();
    let origin = location::user_point(s);
    let term = s.search.text.trim();
    let search_hits = (!term.is_empty()).then(|| {
        s.results.home(s, || match origin {
            Some(_) => index::search_products_near(term, origin),
            None => index::search_products(term),
        })
    });
    let query_count = search_hits.as_ref().map_or(products.len(), |hits| hits.len());
    // Count prospective categories with every other filter still in force.
    let recount = search_hits.is_some()
        || s.business_filter.is_some()
        || s.only_favorites
        || s.explore_price != 0
        || s.explore_distance != 0;
    let mut category_counts = recount.then(CategoryCounts::default);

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

    // Borrow an indexed bucket whenever possible. When recounting, a category
    // must not hide the alternatives that the customer could switch to.
    let candidates: Box<dyn Iterator<Item = usize> + '_> = if invalid_business {
        Box::new(std::iter::empty())
    } else if let Some(hits) = &search_hits {
        Box::new(hits.iter().copied())
    } else if let Some(idx) = s.business_filter {
        Box::new(index::business_products(idx).iter().copied())
    } else if s.category != 0 && !recount {
        Box::new(index::category_products(s.category).iter().copied())
    } else {
        Box::new(0..products.len())
    };

    let favorites = s
        .only_favorites
        .then(|| s.favorites.iter().copied().collect::<HashSet<_>>());
    let mut visible: Vec<(usize, f32)> = Vec::new();
    for idx in candidates {
        let Some(product) = products.get(idx) else {
            continue;
        };
        if selected_business_name.is_some_and(|name| product.business != name) {
            continue;
        }
        if favorites.as_ref().is_some_and(|set| !set.contains(&idx)) {
            continue;
        }
        if !price_matches(price_band, product.price) {
            continue;
        }
        let distance = if need_distance {
            index::product_distance(origin, idx)
        } else {
            0.0
        };
        if !distance_matches(distance_band, distance) {
            continue;
        }
        if let Some(counts) = &mut category_counts {
            counts.total += 1;
            if !product.category.trim().is_empty() {
                let info = counts.by_name.entry(product.category).or_insert(index::CategoryInfo {
                    name: product.category,
                    first_idx: idx,
                    sector: product.sector,
                    count: 0,
                });
                info.count += 1;
            }
        }
        if invalid_category || selected_category_name.is_some_and(|name| product.category != name) {
            continue;
        }
        visible.push((idx, distance));
    }

    match sort {
        1 => visible.sort_by(|a, b| {
            products[a.0]
                .price
                .cmp(&products[b.0].price)
                .then_with(|| a.0.cmp(&b.0))
        }),
        2 => visible.sort_by(|a, b| {
            products[b.0]
                .price
                .cmp(&products[a.0].price)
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
                    .get(products[a.0].business)
                    .copied()
                    .unwrap_or((0.0, 0));
                let (rating_b, count_b) = ratings
                    .get(products[b.0].business)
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

    Matches {
        visible,
        query_count,
        category_counts,
    }
}

struct BusinessList {
    total: usize,
    rows: Vec<(usize, f32)>,
}

fn collect_businesses(s: &State) -> BusinessList {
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
    let total = businesses.len();
    businesses.truncate(BIZ_LIMIT);
    businesses.shrink_to_fit();
    businesses.sort_unstable_by(nearest);
    BusinessList {
        total,
        rows: businesses,
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Picker {
    Categories,
    Businesses,
}

impl Picker {
    /// A Home shortcut reveals the requested group even if it was collapsed.
    /// Read the outgoing panel before navigation commits, so opening a picker
    /// with chat does not override the customer's wide-window preference.
    pub(crate) fn open(self, state: &mut State, tx: &mut Tx) {
        let (section, target) = match self {
            Self::Categories => (0, "explore-cat-all"),
            Self::Businesses => {
                state.explore_biz_query.replace_text("");
                (1, "explore-biz-query")
            }
        };
        state.disclosure.filters[section] = false;
        let ring = tx.focus_visible();
        tx.read_layout("home-scroll", move |s: &mut State, rect, tx| {
            if rect.is_some_and(|[_, _, w, _]| w < FILTER_BREAKPOINT) {
                s.disclosure.narrow_filters = true;
            } else {
                s.explore_filters_open = true;
            }
            tx.focus_when_shown(target, ring);
            tx.scroll_into_view(target);
        });
        state.go_to(1);
    }
}

/// Full-page browsing workspace for Cliente.
pub fn explore_panel(s: &State, t: &Tokens, width: f32) -> El {
    if catalog::products().is_empty() || catalog::businesses().is_empty() {
        return panel_shell("panel-left", t).child(crate::home::catalog_wait_panel(s, t));
    }
    let cats = index::categories();
    let price_band = s.explore_price.min(3);
    let distance_band = s.explore_distance.min(2);
    let sort = s.sort.min(SORT_LABELS.len() - 1);
    let matches = s.results.products(s);
    let visible_count = matches.visible.len();
    let active_control_count = DiscoveryView::Explore.control_count(s);
    let count_label = matches.count_label(s);

    let narrow = width < FILTER_BREAKPOINT;
    let open = if narrow {
        s.disclosure.narrow_filters
    } else {
        s.explore_filters_open
    };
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
        content = content.child(DiscoveryView::Explore.active_filters(
            s,
            t,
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
        let filters = filter_column(s, t, cats, &matches, price_band, distance_band, sort);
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
        body = body.child(results_pane(s, t, matches, remaining));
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
    if width >= 680.0 {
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
        let button = marketplace_ui::filter_row(t, selected, t.panel)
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
            .border(1.0, if selected { t.panel_border } else { Color::TRANSPARENT })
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
    if state.selected == 1 {
        tx.scroll_to_instant("explore-results-scroll", 0.0, 0.0);
    }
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
    matches: &Matches,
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
                0 => categories_group(s, t, cats, matches),
                1 => businesses_group(s, t, &s.results.businesses(s)),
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
    marketplace_ui::catalog_search(
        s,
        t,
        ["explore-search", "explore-search-input", "explore-search-clear"],
        placeholder,
        restart_results,
    )
}

fn categories_group(
    s: &State,
    t: &Tokens,
    cats: &'static [index::CategoryInfo],
    matches: &Matches,
) -> El {
    let all_count = matches
        .category_counts
        .as_ref()
        .map_or_else(|| catalog::products().len(), |counts| counts.total);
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
                format!("Todas las categorías, {}", product_count_label(all_count)),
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
            && index::fold(sector.trim()) == index::fold(items[0].1.name.trim());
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
            let count = matches.category(info).map_or(0, |category| category.count);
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

fn businesses_group(s: &State, t: &Tokens, businesses: &BusinessList) -> El {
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
                text(businesses.total.to_string())
                    .font(theme::CHIP_SUB)
                    .color(if all_selected {
                        t.accent_text
                    } else {
                        t.text_secondary
                    }),
            ),
        ));

    for &(idx, distance) in &businesses.rows {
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
    if businesses.total == 0 {
        list = list.child(
            row().w_full().pl(8.0).py(4.0).child(
                text("Sin negocios que coincidan.")
                    .font(theme::CHIP_SUB)
                    .color(t.text_secondary),
            ),
        );
    } else if businesses.total > BIZ_LIMIT {
        list = list.child(
            row().w_full().pl(8.0).py(4.0).child(
                text(format!(
                    "Mostrando {BIZ_LIMIT} de {}. Escribe para filtrar.",
                    businesses.total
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
        marketplace_ui::filter_row(t, selected, t.panel)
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
            .justify_center()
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
    marketplace_ui::filter_row(t, selected, Color::TRANSPARENT)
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
        .gap(6.0)
        .border(1.0, if selected { t.panel_border } else { Color::TRANSPARENT })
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
        marketplace_ui::filter_row(t, open, t.control)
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
            .on_press(move |state: &mut State| {
                if narrow {
                    state.disclosure.narrow_filters = !open;
                } else {
                    state.explore_filters_open = !open;
                }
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

/// The same filter actions on both surfaces. Home already exposes the
/// favorites toggle and the first three sort choices beside the product grid.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiscoveryView {
    Home,
    Explore,
}

impl DiscoveryView {
    pub(crate) fn control_count(self, s: &State) -> usize {
        let explore = self == Self::Explore;
        (s.category != 0) as usize
            + s.business_filter.is_some() as usize
            + (s.explore_price != 0) as usize
            + (s.explore_distance != 0) as usize
            + (explore && s.only_favorites) as usize
            + (s.sort != 0 && (explore || s.sort >= 3)) as usize
    }

    fn search_input(self) -> &'static str {
        match self {
            Self::Home => "home-search-input",
            Self::Explore => "explore-search-input",
        }
    }

    pub(crate) fn active_filters(self, s: &State, t: &Tokens, show_clear: bool) -> El {
        let home = self == Self::Home;
        let mut chips = row()
            .key(if home { "home-active-filters" } else { "explore-active-filters" })
            .grow(1.0)
            .min_w(0.0)
            .scroll_x()
            .scroll_x_wheel(true)
            .scroll_edge_fade(10.0)
            .gap(6.0);

        if s.category != 0 {
            let name = index::categories()
                .get(s.category - 1)
                .map_or("No disponible", |info| info.name);
            chips = chips.child(active_chip(
                if home { "clear-category-filter" } else { "explore-active-cat" },
                format!("Categoría: {name}"),
                t,
                |state| state.category = 0,
            ));
        }
        if let Some(idx) = s.business_filter {
            let name = catalog::businesses()
                .get(idx)
                .map_or("No disponible", |business| business.name);
            chips = chips.child(active_chip(
                if home { "clear-business-filter" } else { "explore-active-biz" },
                format!("Negocio: {name}"),
                t,
                |state| state.business_filter = None,
            ));
        }
        if s.explore_price != 0 {
            let label = match s.explore_price {
                1 => format!("Menos de {}", home::format_price(2000)),
                2 => format!("{} a {}", home::format_price(2000), home::format_price(5000)),
                _ => format!("Más de {}", home::format_price(5000)),
            };
            chips = chips.child(active_chip(
                if home { "home-active-price" } else { "explore-active-price" },
                label,
                t,
                |state| state.explore_price = 0,
            ));
        }
        if s.explore_distance != 0 {
            chips = chips.child(active_chip(
                if home { "home-active-distance" } else { "explore-active-distance" },
                DISTANCE_LABELS[s.explore_distance.min(2)].to_owned(),
                t,
                |state| state.explore_distance = 0,
            ));
        }
        if !home && s.only_favorites {
            chips = chips.child(active_chip(
                "explore-active-fav",
                "Solo favoritos".to_owned(),
                t,
                |state| state.only_favorites = false,
            ));
        }
        let sort = s.sort.min(SORT_LABELS.len() - 1);
        if sort != 0 && (!home || sort >= 3) {
            chips = chips.child(active_chip(
                if home { "home-active-sort" } else { "explore-active-sort" },
                format!("Orden: {}", SORT_LABELS[sort]),
                t,
                |state| state.sort = 0,
            ));
        }

        let trimmed = s.search.text.trim();
        if !home && !trimmed.is_empty() {
            chips = chips.child(active_chip(
                "explore-search-chip",
                format!("Buscando: {trimmed}"),
                t,
                |state| state.search.replace_text(""),
            ));
        }
        // Keep reset reachable even if a long business name fills the rail.
        let mut strip = row().w_full().center_y().gap(8.0).child(chips);
        if show_clear {
            strip = strip.child(ui::button_tx(
                if home { "home-clear-active" } else { "explore-clear-active" },
                "Limpiar todo",
                None,
                ButtonTone::Secondary,
                ButtonSize::Compact,
                None,
                t,
                move |state, tx| {
                    clear_filters(state);
                    restart_results(state, tx);
                    tx.focus(self.search_input(), false);
                },
            ));
        }
        strip
    }

    pub(crate) fn empty(self, s: &State, matches: &Matches, t: &Tokens) -> El {
        let (key, action_key) = match self {
            Self::Home => ("products-empty", "clear-filters"),
            Self::Explore => ("explore-empty", "explore-clear"),
        };
        // The exact count comes from the original query, before any facets.
        // Never suggest clearing filters if the query itself has no hits.
        let no_query_hits = matches.query_count == 0;
        let recover_query = !s.search.text.trim().is_empty() && !no_query_hits;
        let (glyph, title, hint, action) = if recover_query {
            (
                &SEARCH_ICON,
                "Sin resultados con estos filtros",
                "Quita los filtros y conserva la búsqueda.",
                format!("Ver {}", product_count_label(matches.query_count)),
            )
        } else if s.only_favorites && s.favorites.is_empty() && s.search.text.trim().is_empty() {
            (
                &HEART_ICON,
                "Sin favoritos todavía",
                "Usa el corazón para guardar productos.",
                "Ver catálogo".to_owned(),
            )
        } else if no_query_hits {
            (
                &SEARCH_ICON,
                "Sin productos que coincidan",
                "Prueba con otro producto o negocio.",
                "Limpiar búsqueda".to_owned(),
            )
        } else {
            (
                &SEARCH_ICON,
                "Sin productos con estos filtros",
                "Quita un filtro o vuelve al catálogo.",
                "Limpiar filtros".to_owned(),
            )
        };
        let clear = ui::button_tx(
            action_key,
            action,
            None,
            ButtonTone::Secondary,
            ButtonSize::Compact,
            None,
            t,
            move |state, tx| {
                if recover_query {
                    reset_product_filters(state);
                } else if no_query_hits {
                    state.search.replace_text("");
                } else {
                    clear_filters(state);
                }
                restart_results(state, tx);
                tx.focus(self.search_input(), false);
            },
        );
        ui::empty_block(key, glyph, title, hint, Some(clear), t)
    }
}

fn active_chip(
    key: &'static str,
    label: String,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        marketplace_ui::filter_row(t, true, t.control)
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
            .on_press(move |state: &mut State, tx: &mut Tx| {
                on_press(state);
                restart_results(state, tx);
                // The chip is about to disappear. Keep a visible focus target.
                if state.selected == 1 {
                    tx.focus("explore-search-input", false);
                } else {
                    tx.focus("products-fav-filter", false);
                }
            })
            .child(
                text(label)
                    .font(theme::CHIP_SUB)
                    .color(t.accent_text)
                    .truncate()
                    .max_w(148.0),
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
        scroller = scroller.child(DiscoveryView::Explore.empty(s, &matches, t));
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

/// Leave the search, chosen ordering and layout intact.
pub(crate) fn reset_product_filters(state: &mut State) {
    state.category = 0;
    state.business_filter = None;
    state.only_favorites = false;
    state.explore_price = 0;
    state.explore_distance = 0;
    state.explore_biz_query.replace_text("");
    state.explore_limit = PAGE_SIZE;
}

pub(crate) fn clear_filters(state: &mut State) {
    reset_product_filters(state);
    state.search.replace_text("");
    state.sort = 0;
}

/// Discard transient catalog text and selections at a profile boundary.
/// Keep the saved sort preference separate from the customer's searches.
pub(crate) fn clear_browsing_session(state: &mut State) {
    reset_product_filters(state);
    state.search.replace_text("");
    state.storefront_query.replace_text("");
    state.storefront_category = 0;
    state.storefront_limit = PAGE_SIZE;
    state.command_query.replace_text("");
    state.recent_searches.clear();
    state.disclosure.narrow_filters = false;
    state.results = Default::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_counts_follow_the_business_and_query_across_categories() {
        let mut state = State {
            business_filter: Some(0),
            ..State::default()
        };
        let all = collect_results(&state);
        let counts = all.category_counts.unwrap();
        assert_eq!(counts.total, index::business_products(0).len());
        assert!(counts.by_name.len() > 1);

        state.search.replace_text("producto");
        let filtered = collect_results(&state);
        assert!(!filtered.visible.is_empty() && filtered.visible.len() < counts.total);
        let expected = filtered.category_counts.unwrap();
        assert_eq!(expected.total, filtered.visible.len());
        for (i, category) in index::categories().iter().enumerate() {
            state.category = i + 1;
            let scoped = collect_results(&state);
            let counts = scoped.category_counts.unwrap();
            assert_eq!(counts.total, expected.total);
            assert_eq!(counts.by_name, expected.by_name);
            let count = counts.by_name.get(category.name).map_or(0, |info| info.count);
            assert_eq!(count, scoped.visible.len());
        }
    }

    #[test]
    fn category_counts_apply_price_distance_and_saved_items_together() {
        let business = &catalog::businesses()[0];
        let mut state = State {
            only_favorites: true,
            favorites: vec![1, 11, 12, 18, 42],
            explore_price: 2,
            explore_distance: 1,
            user_location: Some(location::UserLocation {
                label: "Prueba".to_owned(),
                lat: business.lat - 0.006,
                lng: business.lng,
            }),
            ..State::default()
        };
        state.search.replace_text("producto");
        let all = state.results.products(&state);
        let ids: Vec<_> = all.visible.iter().map(|hit| hit.0).collect();
        // 1 and 42 are outside the price band. 11 is outside the radius.
        assert_eq!(ids, vec![12, 18]);
        let counts = all.category_counts.as_ref().unwrap();
        assert_eq!(counts.total, 2);
        for (i, category) in index::categories().iter().enumerate() {
            state.category = i + 1;
            let selected = state.results.products(&state);
            let count = counts.by_name.get(category.name).map_or(0, |info| info.count);
            assert_eq!(count, selected.visible.len());
            assert_eq!(selected.category_counts.as_ref().unwrap().total, 2);
        }
        state.category = 0;
        state.favorites.retain(|&id| id != 12);
        assert_eq!(state.results.products(&state).visible.len(), 1);
        state.user_location = None;
        assert!(state.results.products(&state).visible.is_empty());
    }

    #[test]
    fn business_search_and_pagination_do_not_rebuild_the_product_list() {
        let mut state = State::default();
        state.search.replace_text("producto");
        let original = state.results.products(&state);
        let all = state.results.businesses(&state);
        state.go_to(1);
        state.explore_limit += PAGE_SIZE;
        state.disclosure.explore_list = true;
        state.explore_biz_query.replace_text("PANADERIA");
        let picker = state.results.businesses(&state);
        assert_eq!(picker.total, 1);
        assert_eq!(picker.rows[0].0, 3);
        assert!(all.total > picker.total);
        assert!(Rc::ptr_eq(&original, &state.results.products(&state)));
        state.explore_price = 2;
        let filtered = state.results.products(&state);
        assert!(!Rc::ptr_eq(&original, &filtered));
        assert!(Rc::ptr_eq(&picker, &state.results.businesses(&state)));
        let hits = state.results.home(&state, || panic!("ranked search was discarded"));
        assert_eq!(hits.len(), filtered.query_count);
    }

    #[test]
    fn prices_and_distances_have_unambiguous_inclusive_boundaries() {
        for (price, expected) in [(1999, 1), (2000, 2), (5000, 2), (5001, 3)] {
            let bands: Vec<_> = (1..=3).filter(|&b| price_matches(b, price)).collect();
            assert_eq!(bands, vec![expected]);
        }
        assert!(distance_matches(1, 1.0));
        assert!(!distance_matches(1, 1.001));
        assert!(distance_matches(2, 3.0));
        assert!(!distance_matches(2, 3.001));
        assert!(!distance_matches(2, f32::INFINITY));
    }
}
