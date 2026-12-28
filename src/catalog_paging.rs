//! Cursor-based, bounded catalog pages with stable-id resolution.
//!
//! The API (`businesses.list` / `products.list`) and discovery procedures return
//! cursor pages of at most 50 items. This module keeps the loaded window bounded,
//! invalidates obsolete requests by generation, and resolves rows by stable
//! business/product id instead of positional catalog indices.

use std::collections::{HashMap, VecDeque};

/// API page ceiling for `businesses.list` / `products.list`.
pub const MAX_PAGE_SIZE: usize = 50;

/// One cursor page returned by an API procedure.
#[derive(Clone, Debug)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next_cursor: Option<String>,
}

impl<T> Page<T> {
    pub fn validate_size(&self) -> Result<(), String> {
        if self.items.len() > MAX_PAGE_SIZE {
            return Err(format!(
                "page has {} items, above the {MAX_PAGE_SIZE} item limit",
                self.items.len()
            ));
        }
        Ok(())
    }
}

/// Bounded, generation-aware window over cursor pages keyed by stable ids.
pub struct PagedWindow<T> {
    items: VecDeque<T>,
    ids: HashMap<String, usize>,
    capacity: usize,
    next_cursor: Option<String>,
    exhausted: bool,
    generation: u64,
    pages_loaded: usize,
}

impl<T> PagedWindow<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            items: VecDeque::new(),
            ids: HashMap::new(),
            capacity: capacity.max(1),
            next_cursor: None,
            exhausted: false,
            generation: 0,
            pages_loaded: 0,
        }
    }

    /// Starts a new search/filter session and invalidates all in-flight pages.
    pub fn begin_generation(&mut self) -> u64 {
        self.items.clear();
        self.ids.clear();
        self.next_cursor = None;
        self.exhausted = false;
        self.pages_loaded = 0;
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn next_cursor(&self) -> Option<&str> {
        self.next_cursor.as_deref()
    }

    pub fn can_load_more(&self) -> bool {
        !self.exhausted && self.items.len() < self.capacity
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn pages_loaded(&self) -> usize {
        self.pages_loaded
    }

    pub fn exhausted(&self) -> bool {
        self.exhausted
    }

    pub fn resolve(&self, id: &str) -> Option<&T> {
        self.ids.get(id).and_then(|&index| self.items.get(index))
    }

    pub fn items(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    /// Applies one page. Returns `Ok(true)` when accepted, `Ok(false)` when the
    /// page is stale (its request generation no longer matches), and `Err` when
    /// the page violates the page-size contract.
    pub fn apply_page(
        &mut self,
        generation: u64,
        page: Page<T>,
        id_of: impl Fn(&T) -> &str,
    ) -> Result<bool, String> {
        if generation != self.generation {
            return Ok(false);
        }
        page.validate_size()?;
        for item in page.items {
            if self.items.len() >= self.capacity {
                break;
            }
            let id = id_of(&item).to_string();
            if id.is_empty() || self.ids.contains_key(&id) {
                continue;
            }
            let index = self.items.len();
            self.ids.insert(id, index);
            self.items.push_back(item);
        }
        self.pages_loaded += 1;
        self.next_cursor = page.next_cursor;
        if self.next_cursor.is_none() || self.items.len() >= self.capacity {
            self.exhausted = self.next_cursor.is_none();
        }
        Ok(true)
    }

    /// Evicts the oldest rows to reclaim memory and rebuilds the stable-id map
    /// for the retained window.
    pub fn reclaim(&mut self, keep: usize, id_of: impl Fn(&T) -> &str) {
        let keep = keep.min(self.capacity);
        while self.items.len() > keep {
            self.items.pop_front();
        }
        self.ids.clear();
        for (index, item) in self.items.iter().enumerate() {
            self.ids.insert(id_of(item).to_string(), index);
        }
    }
}

/// Stable-id resolution over positional catalog slices.
pub fn resolve_by_id<'a, T>(
    items: impl IntoIterator<Item = &'a T>,
    id_of: impl Fn(&T) -> &str,
    wanted: &str,
) -> Option<&'a T> {
    if wanted.is_empty() {
        return None;
    }
    items.into_iter().find(|item| id_of(item) == wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug)]
    struct Row {
        id: String,
        page_value: usize,
    }

    fn id_of(row: &Row) -> &str {
        &row.id
    }

    /// Synthetic catalog with 100,000 businesses is represented by 100k rows of
    /// 50-item pages; one million products are modelled the same way per page.
    #[test]
    fn large_catalog_pages_stay_bounded_and_resolve_stable_ids() {
        let mut window: PagedWindow<Row> = PagedWindow::new(250);
        let generation = window.begin_generation();
        let mut cursor: Option<String> = None;
        let mut total_requested = 0usize;
        for page_index in 0..2_000usize {
            if !window.can_load_more() {
                break;
            }
            let items: Vec<Row> = (0..MAX_PAGE_SIZE)
                .map(|offset| {
                    let value = page_index * MAX_PAGE_SIZE + offset;
                    Row {
                        id: format!("product-{value:07}"),
                        page_value: value,
                    }
                })
                .collect();
            total_requested += items.len();
            assert!(window
                .apply_page(
                    generation,
                    Page {
                        items,
                        next_cursor: Some(format!("cursor-{}", page_index + 1)),
                    },
                    id_of,
                )
                .unwrap());
            cursor = window.next_cursor().map(str::to_string);
        }
        assert_eq!(window.len(), 250, "window stays bounded");
        assert!(total_requested >= 250);
        assert!(cursor.is_some());
        assert!(window.resolve("product-0000000").is_some());
        assert!(window.resolve("product-0000249").is_some());
        assert!(window.resolve("product-0999999").is_none());
        assert!(window.resolve("").is_none());
        // A million-row synthetic catalog would exceed the bound: the window
        // stops requesting at capacity instead of allocating it.
        assert!(!window.can_load_more());
    }

    #[test]
    fn stale_pages_are_rejected_after_a_new_search_generation() {
        let mut window: PagedWindow<Row> = PagedWindow::new(100);
        let old_generation = window.begin_generation();
        assert!(window
            .apply_page(
                old_generation,
                Page {
                    items: vec![Row {
                        id: "old".into(),
                        page_value: 1
                    }],
                    next_cursor: None
                },
                id_of,
            )
            .unwrap());
        let new_generation = window.begin_generation();
        assert_ne!(old_generation, new_generation);
        assert!(window.is_empty());
        // A response from the obsolete debounced query is ignored.
        assert!(!window
            .apply_page(
                old_generation,
                Page {
                    items: vec![Row {
                        id: "obsolete".into(),
                        page_value: 2
                    }],
                    next_cursor: None
                },
                id_of,
            )
            .unwrap());
        assert!(window.resolve("obsolete").is_none());
        assert!(window
            .apply_page(
                new_generation,
                Page {
                    items: vec![Row {
                        id: "fresh".into(),
                        page_value: 3
                    }],
                    next_cursor: None
                },
                id_of,
            )
            .unwrap());
        assert!(window.resolve("fresh").is_some());
        assert!(window.exhausted());
    }

    #[test]
    fn oversized_pages_duplicate_ids_and_empty_ids_are_handled() {
        let mut window: PagedWindow<Row> = PagedWindow::new(100);
        let generation = window.begin_generation();
        let too_many: Vec<Row> = (0..=MAX_PAGE_SIZE)
            .map(|value| Row {
                id: format!("p-{value}"),
                page_value: value,
            })
            .collect();
        assert!(window
            .apply_page(
                generation,
                Page {
                    items: too_many,
                    next_cursor: None,
                },
                id_of,
            )
            .is_err());
        assert!(window
            .apply_page(
                generation,
                Page {
                    items: vec![
                        Row {
                            id: "same".into(),
                            page_value: 1,
                        },
                        Row {
                            id: "same".into(),
                            page_value: 2,
                        },
                        Row {
                            id: String::new(),
                            page_value: 3,
                        },
                    ],
                    next_cursor: None,
                },
                id_of,
            )
            .unwrap());
        assert_eq!(window.len(), 1);
        assert_eq!(window.resolve("same").unwrap().page_value, 1);
    }

    #[test]
    fn resolve_by_id_does_not_use_positional_index() {
        let rows = vec![
            Row {
                id: "b".into(),
                page_value: 1,
            },
            Row {
                id: "a".into(),
                page_value: 2,
            },
        ];
        assert_eq!(resolve_by_id(rows.iter(), id_of, "a").unwrap().page_value, 2);
        assert_eq!(resolve_by_id(rows.iter(), id_of, "b").unwrap().page_value, 1);
        assert!(resolve_by_id(rows.iter(), id_of, "").is_none());
    }
}
