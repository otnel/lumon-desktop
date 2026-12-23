//! Merchant catalog management.
//!
//! Signed-in Negocio accounts create their own local business and manage its
//! catalog (add, edit, hide/show and remove products and categories). Local
//! businesses and available products are synced into the runtime catalog so
//! Cliente can discover, open and buy them in the same flow as the bundled
//! snapshot. Local data persists in the prefs file.

use rune::{
    Align, El, ScrollSpec, TextEdit, col, el, icon, row, text, text_input,
};

use crate::Role;
use crate::State;
use crate::catalog;
use crate::icons::{CHECK_ICON, EDIT_ICON, PLUS_ICON, PRODUCTS_ICON, STORE_ICON, TRASH_ICON, X_ICON};
use crate::location;
use crate::theme::{self, Tokens};
use crate::view::{interactive, panel_shell};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalBusiness {
    pub id: u32,
    pub owner_email: String,
    pub name: String,
    pub category: String,
    pub address: String,
    pub zone_idx: usize,
    pub prep_minutes: u32,
}

#[derive(Default)]
pub struct BusinessDraft {
    pub name: TextEdit,
    pub category: TextEdit,
    pub address: TextEdit,
    pub zone: usize,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MerchantProduct {
    pub id: u32,
    pub business_idx: usize,
    pub name: String,
    pub description: String,
    pub category: String,
    pub price: i64,
    pub available: bool,
}

pub struct ProductDraft {
    pub editing: Option<u32>,
    pub business_idx: usize,
    pub name: TextEdit,
    pub description: TextEdit,
    pub category: TextEdit,
    pub price: TextEdit,
    pub available: bool,
    pub error: Option<String>,
}

pub struct MerchantState {
    pub products: Vec<MerchantProduct>,
    pub next_id: u32,
    pub draft: Option<ProductDraft>,
    pub local_businesses: Vec<LocalBusiness>,
    pub next_business_id: u32,
    pub business_draft: BusinessDraft,
}

impl Default for MerchantState {
    fn default() -> Self {
        Self {
            products: Vec::new(),
            next_id: 1,
            draft: None,
            local_businesses: Vec::new(),
            next_business_id: 1,
            business_draft: BusinessDraft {
                name: TextEdit::default(),
                category: TextEdit::new("Comercios locales"),
                address: TextEdit::default(),
                zone: 0,
                error: None,
            },
        }
    }
}

/// The signed-in Negocio account's own business index in the unified
/// catalog (bundled snapshot followed by local businesses). `None` in
/// pre-auth/headless scenes or when the account has not created a business.
pub fn owned_business_index(s: &State) -> Option<usize> {
    let account = s.account.as_ref()?;
    if account.role != Role::Negocio {
        return None;
    }
    s.merchant
        .local_businesses
        .iter()
        .position(|b| b.owner_email == account.email)
        .map(|pos| catalog::SNAPSHOT_BUSINESSES.len() + pos)
}

/// Push the local merchant overlay into the runtime catalog. Cliente
/// surfaces read the same unified catalog indices.
pub fn sync_catalog(state: &State) {
    let businesses: Vec<catalog::LocalBusinessInput> = state
        .merchant
        .local_businesses
        .iter()
        .map(|b| {
            let zone = &location::ZONES[b.zone_idx.min(location::ZONES.len() - 1)];
            let angle = b.id as f32 * 1.37;
            let dlat = angle.sin() * 0.0012;
            let dlng = angle.cos() * 0.0012;
            catalog::LocalBusinessInput {
                name: b.name.clone(),
                category: b.category.clone(),
                address: b.address.clone(),
                prep_minutes: b.prep_minutes,
                lat: zone.lat + dlat,
                lng: zone.lng + dlng,
            }
        })
        .collect();
    let mut products: Vec<catalog::LocalProductInput> = Vec::new();
    for p in &state.merchant.products {
        if !p.available {
            continue;
        }
        let business_name = if p.business_idx < catalog::SNAPSHOT_BUSINESSES.len() {
            catalog::SNAPSHOT_BUSINESSES[p.business_idx].name.to_string()
        } else {
            let local_idx = p.business_idx - catalog::SNAPSHOT_BUSINESSES.len();
            match state.merchant.local_businesses.get(local_idx) {
                Some(b) => b.name.clone(),
                None => continue,
            }
        };
        products.push(catalog::LocalProductInput {
            name: p.name.clone(),
            description: p.description.clone(),
            price: p.price,
            business: business_name,
            category: p.category.clone(),
        });
    }
    catalog::set_local(&businesses, &products);
}

/// Create the signed-in Negocio account's own local business.
pub fn create_business(state: &mut State) {
    let name = state.merchant.business_draft.name.text.trim().to_string();
    if name.is_empty() {
        state.merchant.business_draft.error =
            Some("Ingresa el nombre de tu negocio.".to_string());
        return;
    }
    if name.chars().count() > 60 {
        state.merchant.business_draft.error =
            Some("El nombre admite hasta 60 caracteres.".to_string());
        return;
    }
    let category = state.merchant.business_draft.category.text.trim().to_string();
    let category = if category.is_empty() {
        "Comercios locales".to_string()
    } else {
        category
    };
    if category.chars().count() > 40 {
        state.merchant.business_draft.error =
            Some("La categoría admite hasta 40 caracteres.".to_string());
        return;
    }
    let address = state.merchant.business_draft.address.text.trim().to_string();
    if address.chars().count() > 100 {
        state.merchant.business_draft.error =
            Some("La dirección admite hasta 100 caracteres.".to_string());
        return;
    }
    if state.merchant.local_businesses.len() >= 32 {
        state.merchant.business_draft.error =
            Some("Se alcanzó el máximo local de 32 negocios.".to_string());
        return;
    }
    let owner = state
        .account
        .as_ref()
        .map(|a| a.email.clone())
        .unwrap_or_else(|| "demo@local".to_string());
    if state
        .merchant
        .local_businesses
        .iter()
        .any(|b| b.owner_email == owner && state.account.is_some())
    {
        state.merchant.business_draft.error =
            Some("Tu cuenta ya tiene un negocio registrado.".to_string());
        return;
    }
    let id = state.merchant.next_business_id.max(1);
    state.merchant.next_business_id = id + 1;
    let zone = state
        .merchant
        .business_draft
        .zone
        .min(location::ZONES.len() - 1);
    state.merchant.local_businesses.push(LocalBusiness {
        id,
        owner_email: owner,
        name,
        category,
        address,
        zone_idx: zone,
        prep_minutes: 25,
    });
    let pos = state.merchant.local_businesses.len() - 1;
    state.negocio_business = catalog::SNAPSHOT_BUSINESSES.len() + pos;
    state.merchant.business_draft = BusinessDraft {
        name: TextEdit::default(),
        category: TextEdit::new("Comercios locales"),
        address: TextEdit::default(),
        zone: 0,
        error: None,
    };
    sync_catalog(state);
}

fn default_category(business_idx: usize) -> String {
    let business = catalog::businesses()
        .get(business_idx)
        .map(|b| b.name)
        .unwrap_or("");
    catalog::products()
        .iter()
        .find(|p| p.business == business)
        .map(|p| p.category.to_string())
        .unwrap_or_else(|| "Varios".to_string())
}

pub fn open_new(state: &mut State, business_idx: usize) {
    let category = default_category(business_idx);
    state.merchant.draft = Some(ProductDraft {
        editing: None,
        business_idx,
        name: TextEdit::default(),
        description: TextEdit::default(),
        category: TextEdit::new(category),
        price: TextEdit::default(),
        available: true,
        error: None,
    });
}

pub fn open_edit(state: &mut State, id: u32) {
    let Some(product) = state.merchant.products.iter().find(|p| p.id == id).cloned() else {
        return;
    };
    state.merchant.draft = Some(ProductDraft {
        editing: Some(id),
        business_idx: product.business_idx,
        name: TextEdit::new(product.name),
        description: TextEdit::new(product.description),
        category: TextEdit::new(product.category),
        price: TextEdit::new(product.price.to_string()),
        available: product.available,
        error: None,
    });
}

pub fn close_form(state: &mut State) {
    state.merchant.draft = None;
}

pub fn delete(state: &mut State, id: u32) {
    state.merchant.products.retain(|p| p.id != id);
    sync_catalog(state);
}

pub fn toggle_available(state: &mut State, id: u32) {
    if let Some(product) = state.merchant.products.iter_mut().find(|p| p.id == id) {
        product.available = !product.available;
    }
    sync_catalog(state);
}

pub fn save(state: &mut State) {
    let product_count = state.merchant.products.len();
    let Some(draft) = state.merchant.draft.as_mut() else {
        return;
    };
    let name = draft.name.text.trim().to_string();
    if name.is_empty() {
        draft.error = Some("Ingresa el nombre del producto.".to_string());
        return;
    }
    if name.chars().count() > 80 {
        draft.error = Some("El nombre admite hasta 80 caracteres.".to_string());
        return;
    }
    let digits: String = draft
        .price
        .text
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    let Ok(price) = digits.parse::<i64>() else {
        draft.error = Some("Ingresa un precio válido en colones.".to_string());
        return;
    };
    if price <= 0 || price > 99_999_999 {
        draft.error = Some("El precio debe estar entre ₡1 y ₡99.999.999.".to_string());
        return;
    }
    let category = draft.category.text.trim().to_string();
    let category = if category.is_empty() {
        "Varios".to_string()
    } else {
        category
    };
    if category.chars().count() > 60 {
        draft.error = Some("La categoría admite hasta 60 caracteres.".to_string());
        return;
    }
    let editing = draft.editing;
    let business_idx = draft.business_idx;
    let description = draft.description.text.trim().to_string();
    if description.chars().count() > 400 {
        draft.error = Some("La descripción admite hasta 400 caracteres.".to_string());
        return;
    }
    if editing.is_none() && product_count >= 256 {
        draft.error = Some("El catálogo local alcanzó el máximo de 256 productos.".to_string());
        return;
    }
    let available = draft.available;

    if let Some(id) = editing {
        if let Some(product) = state.merchant.products.iter_mut().find(|p| p.id == id) {
            product.name = name;
            product.description = description;
            product.category = category;
            product.price = price;
            product.available = available;
        }
    } else {
        let id = state.merchant.next_id.max(1);
        state.merchant.next_id = id + 1;
        state.merchant.products.push(MerchantProduct {
            id,
            business_idx,
            name,
            description,
            category,
            price,
            available,
        });
    }
    state.merchant.draft = None;
    sync_catalog(state);
}

/// Modal product form for the selected merchant business.
pub fn product_form(s: &State, t: &Tokens) -> El {
    let Some(draft) = s.merchant.draft.as_ref() else {
        return col();
    };
    let title = if draft.editing.is_some() {
        "Editar producto"
    } else {
        "Nuevo producto"
    };

    let field = |key: &'static str,
                 label: &'static str,
                 placeholder: &'static str,
                 edit: &TextEdit,
                 bind: fn(&mut State) -> Option<&mut TextEdit>,
                 multiline: bool| {
        let mut input = text_input(edit, theme::BODY)
            .key(key)
            .label(label)
            .placeholder(placeholder, t.text_secondary)
            .color(t.text)
            .align_y(Align::Center)
            .grow(1.0)
            .shrink()
            .h(if multiline { 76.0 } else { 38.0 })
            .on_edit_opt(bind);
        if !multiline {
            input = input.single_line();
        }
        col()
            .w_full()
            .gap(6.0)
            .child(text(label).font(theme::CARD_TITLE).color(t.text))
            .child(
                row()
                    .w_full()
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .focus_within_ring(1.5, 0.0, t.accent)
                    .px(13.0)
                    .py(if multiline { 8.0 } else { 4.0 })
                    .child(input),
            )
    };

    let availability = interactive(
        row()
            .key("merchant-product-available")
            .role("switch")
            .label("Disponible")
            .checked(draft.available)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(36.0)
            .px(12.0)
            .gap(8.0)
            .radius(18.0)
            .center_y()
            .fill(if draft.available { t.accent_soft } else { t.control })
            .border(
                1.0,
                if draft.available { t.accent } else { t.panel_border },
            )
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| {
                if let Some(draft) = state.merchant.draft.as_mut() {
                    draft.available = !draft.available;
                }
            })
            .child(
                el().size(18.0, 18.0)
                    .radius(9.0)
                    .center()
                    .fill(if draft.available { t.accent } else { t.control_strong })
                    .child(if draft.available {
                        icon(&CHECK_ICON, 11.0).color(t.on_accent)
                    } else {
                        el()
                    }),
            )
            .child(
                text("Disponible para venta")
                    .font(theme::TAB_LABEL)
                    .color(t.text),
            ),
    );

    let close = interactive(
        row()
            .key("merchant-product-close")
            .role("button")
            .label("Cerrar")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .size(30.0, 30.0)
            .radius(15.0)
            .center()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| close_form(state))
            .child(icon(&X_ICON, 14.0).color(t.text_secondary)),
    );
    let cancel = interactive(
        row()
            .key("merchant-product-cancel")
            .role("button")
            .label("Cancelar")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(42.0)
            .px(16.0)
            .radius(21.0)
            .center_y()
            .fill(t.control)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(|state: &mut State| close_form(state))
            .child(text("Cancelar").font(theme::TAB_LABEL).color(t.text)),
    );
    let save_button = interactive(
        row()
            .key("merchant-product-save")
            .role("button")
            .label(if draft.editing.is_some() {
                "Guardar producto"
            } else {
                "Crear producto"
            })
            .focusable(true)
            .press_on_return()
            .default_button()
            .focus_ring(2.0, 2.0, t.accent)
            .h(42.0)
            .px(18.0)
            .radius(21.0)
            .center_y()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| save(state))
            .child(
                text(if draft.editing.is_some() {
                    "Guardar producto"
                } else {
                    "Crear producto"
                })
                .font(theme::BUTTON)
                .color(t.on_accent),
            ),
    );

    let mut body = col()
        .key("merchant-product-form")
        .role("dialog")
        .label(title)
        .w(520.0)
        .radius(22.0)
        .fill(t.panel)
        .border(1.0, t.panel_border)
        .border_layout()
        .clip_rounded(22.0)
        .modal_tx(true, |state: &mut State, _tx| close_form(state))
        .on_escape(|state: &mut State, _tx| close_form(state))
        .padding(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    row()
                        .center_y()
                        .gap(10.0)
                        .child(icon(&PRODUCTS_ICON, 18.0).color(t.accent_text))
                        .child(text(title).font(theme::SECTION_TITLE).color(t.text)),
                )
                .child(close),
        );

    if let Some(error) = &draft.error {
        body = body.child(
            row()
                .key("merchant-product-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(
                    text(error.clone())
                        .font(theme::CHIP_TITLE)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }

    body = body
        .child(field(
            "merchant-product-name",
            "Nombre",
            "Ej. Casado especial",
            &draft.name,
            |state| state.merchant.draft.as_mut().map(|d| &mut d.name),
            false,
        ))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(field(
                            "merchant-product-price",
                            "Precio (₡)",
                            "4000",
                            &draft.price,
                            |state| state.merchant.draft.as_mut().map(|d| &mut d.price),
                            false,
                        )),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(field(
                            "merchant-product-category",
                            "Categoría del negocio",
                            "Ej. Casados",
                            &draft.category,
                            |state| state.merchant.draft.as_mut().map(|d| &mut d.category),
                            false,
                        )),
                ),
        )
        .child(field(
            "merchant-product-description",
            "Descripción",
            "Ingredientes, acompañantes o detalles",
            &draft.description,
            |state| state.merchant.draft.as_mut().map(|d| &mut d.description),
            true,
        ))
        .child(availability)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_end()
                .gap(8.0)
                .child(cancel)
                .child(save_button),
        );

    row()
        .key("merchant-product-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(t.scrim)
        .child(body)
}

/// Compact product management row for a locally-created product.
pub fn local_product_row(product: &MerchantProduct, t: &Tokens) -> El {
    let id = product.id;
    let available = product.available;
    let category = product.category.clone();
    let price = format!("₡{}", product.price);
    col()
        .key(format!("merchant-local-product-{id}"))
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(14.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    el().size(44.0, 44.0)
                        .radius(11.0)
                        .fill(t.accent_soft)
                        .center()
                        .shrink()
                        .child(icon(&PRODUCTS_ICON, 17.0).color(t.accent_text)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(product.name.clone())
                                .font(theme::CARD_TITLE)
                                .color(t.text)
                                .truncate(),
                        )
                        .child(
                            text(format!("{category} · {price}"))
                                .font(theme::CHIP_SUB)
                                .color(t.text_secondary),
                        ),
                )
                .child(
                    row()
                        .h(22.0)
                        .px(8.0)
                        .radius(11.0)
                        .center_y()
                        .fill(if available { t.success_soft } else { t.control_strong })
                        .border(1.0, t.panel_border)
                        .border_layout()
                        .child(
                            text(if available { "Disponible" } else { "Oculto" })
                                .font(theme::CHIP_SUB)
                                .color(if available { t.success } else { t.text_secondary }),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(action_pill(
                    format!("merchant-toggle-{id}"),
                    if available { "Ocultar" } else { "Mostrar" },
                    &EDIT_ICON,
                    t,
                    move |state| toggle_available(state, id),
                ))
                .child(action_pill(
                    format!("merchant-edit-{id}"),
                    "Editar",
                    &EDIT_ICON,
                    t,
                    move |state| open_edit(state, id),
                ))
                .child(action_pill(
                    format!("merchant-delete-{id}"),
                    "Eliminar",
                    &TRASH_ICON,
                    t,
                    move |state| delete(state, id),
                )),
        )
}

fn action_pill(
    key: String,
    label: &'static str,
    glyph: &'static rune::Icon,
    t: &Tokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(32.0)
            .px(10.0)
            .gap(5.0)
            .radius(16.0)
            .center_y()
            .fill(t.panel)
            .border(1.0, t.panel_border)
            .border_layout()
            .hover(t.hover)
            .press(t.press)
            .on_press(move |state: &mut State| on_press(state))
            .child(icon(glyph, 12.0).color(t.text_secondary))
            .child(text(label).font(theme::CHIP_TITLE).color(t.text)),
    )
}

pub fn add_button(key: &'static str, t: &Tokens, business_idx: usize) -> El {
    interactive(
        row()
            .key(key)
            .role("button")
            .label("Agregar producto")
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 2.0, t.accent)
            .h(34.0)
            .px(12.0)
            .gap(6.0)
            .radius(17.0)
            .center_y()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(move |state: &mut State| open_new(state, business_idx))
            .child(icon(&PLUS_ICON, 13.0).color(t.on_accent))
            .child(text("Nuevo producto").font(theme::TAB_LABEL).color(t.on_accent)),
    )
}

/// Signed-in Negocio onboarding: create the account's own business before
/// managing its catalog. Keeps merchant ownership tied to the account.
pub fn business_setup_panel(s: &State, t: &Tokens) -> El {
    let draft = &s.merchant.business_draft;

    let field = |key: &'static str,
                 label: &'static str,
                 placeholder: &'static str,
                 edit: &TextEdit,
                 bind: fn(&mut State) -> Option<&mut TextEdit>| {
        let input = text_input(edit, theme::BODY)
            .key(key)
            .label(label)
            .placeholder(placeholder, t.text_secondary)
            .color(t.text)
            .align_y(Align::Center)
            .grow(1.0)
            .shrink()
            .h(38.0)
            .single_line()
            .on_edit_opt(bind);
        col()
            .w_full()
            .gap(6.0)
            .child(text(label).font(theme::CARD_TITLE).color(t.text))
            .child(
                row()
                    .w_full()
                    .radius(14.0)
                    .fill(t.control)
                    .border(1.0, t.panel_border)
                    .border_layout()
                    .focus_within_ring(1.5, 0.0, t.accent)
                    .px(13.0)
                    .py(4.0)
                    .child(input),
            )
    };

    let mut zone_pills = row().key("business-zone-pills").w_full().flex_wrap().gap(8.0);
    for (idx, zone) in location::ZONES.iter().enumerate() {
        let active = draft.zone == idx;
        zone_pills = zone_pills.child(interactive(
            row()
                .key(format!("business-zone-{idx}"))
                .role("radio")
                .label(zone.name)
                .checked(active)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 2.0, t.accent)
                .h(34.0)
                .px(12.0)
                .radius(17.0)
                .center_y()
                .fill(if active { t.accent } else { t.control })
                .border(1.0, if active { t.accent } else { t.panel_border })
                .border_layout()
                .hover(t.hover)
                .press(t.press)
                .on_press(move |state: &mut State| state.merchant.business_draft.zone = idx)
                .child(
                    text(zone.name)
                        .font(theme::TAB_LABEL)
                        .color(if active { t.on_accent } else { t.text }),
                ),
        ));
    }

    let mut form = col()
        .key("business-setup")
        .w_full()
        .max_w(620.0)
        .padding(18.0)
        .gap(12.0)
        .radius(18.0)
        .fill(t.control)
        .border(1.0, t.panel_border)
        .border_layout()
        .child(
            row()
                .center_y()
                .gap(10.0)
                .child(
                    el().size(36.0, 36.0)
                        .radius(12.0)
                        .center()
                        .fill(t.accent_soft)
                        .child(icon(&STORE_ICON, 17.0).color(t.accent_text)),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Tu negocio").font(theme::SECTION_TITLE).color(t.text))
                        .child(
                            text("Crea el negocio de tu cuenta para publicar tu catálogo. El Cliente podrá verlo y comprar tus productos.")
                                .font(theme::CAPTION)
                                .color(t.text_secondary)
                                .wrap(),
                        ),
                ),
        );

    if let Some(error) = &draft.error {
        form = form.child(
            row()
                .key("business-setup-error")
                .role("alert")
                .w_full()
                .px(12.0)
                .py(9.0)
                .radius(12.0)
                .fill(t.danger_soft)
                .border(1.0, t.danger)
                .border_layout()
                .child(text(error.clone()).font(theme::CHIP_TITLE).color(t.danger).wrap()),
        );
    }

    let submit = interactive(
        row()
            .key("business-create")
            .role("button")
            .label("Crear mi negocio")
            .focusable(true)
            .press_on_return()
            .default_button()
            .focus_ring(2.0, 2.0, t.accent)
            .h(40.0)
            .px(16.0)
            .radius(20.0)
            .center_y()
            .fill(t.accent)
            .border(1.0, t.accent)
            .border_layout()
            .hover_fill(t.accent_hover)
            .hover_border(t.accent_hover)
            .press_fill(t.accent_press)
            .on_press(|state: &mut State| create_business(state))
            .child(text("Crear mi negocio").font(theme::BUTTON).color(t.on_accent)),
    );

    form = form
        .child(field(
            "business-name",
            "Nombre del negocio",
            "Ej. Soda La Marina",
            &draft.name,
            |state| Some(&mut state.merchant.business_draft.name),
        ))
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(220.0)
                        .child(field(
                            "business-category",
                            "Categoría",
                            "Ej. Restaurantes",
                            &draft.category,
                            |state| Some(&mut state.merchant.business_draft.category),
                        )),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(220.0)
                        .child(field(
                            "business-address",
                            "Dirección",
                            "Ej. Avenida 2, 150 m norte del parque",
                            &draft.address,
                            |state| Some(&mut state.merchant.business_draft.address),
                        )),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Zona de entrega").font(theme::CARD_TITLE).color(t.text))
                .child(zone_pills),
        )
        .child(row().w_full().justify_end().child(submit));

    let scroll = col()
        .key("business-setup-scroll")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .min_w(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(form);

    panel_shell("panel-left", t).child(scroll)
}
