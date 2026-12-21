import json

import os
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))).replace(chr(92), '/')
DESK = ROOT

cats = json.load(open(os.environ.get('LUMON_EXPORT_DIR', r'C:/Users/lejze/AppData/Local/Temp') + '/roots.json', encoding='utf-8'))[0]['results']
products = json.load(open(os.environ.get('LUMON_EXPORT_DIR', r'C:/Users/lejze/AppData/Local/Temp') + '/products_full.json', encoding='utf-8'))[0]['results']
businesses = json.load(open(os.environ.get('LUMON_EXPORT_DIR', r'C:/Users/lejze/AppData/Local/Temp') + '/businesses_full.json', encoding='utf-8'))[0]['results']
groups = json.load(open(os.environ.get('LUMON_EXPORT_DIR', r'C:/Users/lejze/AppData/Local/Temp') + '/optgroups.json', encoding='utf-8'))[0]['results']
options = json.load(open(os.environ.get('LUMON_EXPORT_DIR', r'C:/Users/lejze/AppData/Local/Temp') + '/optrows.json', encoding='utf-8'))[0]['results']

cat_files = {
    'automotive': 'automotive',
    'beauty-health-personal-care': 'beauty-health-personal-care',
    'books-media-entertainment': 'books-media-entertainment',
    'clothing-fashion': 'clothing-fashion',
    'electronics-technology': 'electronics-technology',
    'food-beverage': 'food-beverage',
    'home-furniture-decor': 'home-furniture-decor',
    'pet-supplies-services': 'pet-supplies-services',
    'sports-outdoors-recreation': 'sports-outdoors-recreation',
    'toys-hobbies-collectibles': 'toys-hobbies-collectibles',
}

biz_idx = {b['name']: i for i, b in enumerate(businesses)}

opts_by_group = {}
for o in options:
    opts_by_group.setdefault(o['group_id'], []).append(o)
groups_by_product = {}
for g in groups:
    groups_by_product.setdefault(g['product_id'], []).append(g)
for lst in groups_by_product.values():
    lst.sort(key=lambda g: g['sort_order'])

BS = chr(92)
def esc(s):
    return (s or '').replace(BS, BS + BS).replace('"', BS + '"').replace('\n', BS + 'n').replace('\r', '')

def f32(v):
    # Short decimal literal that Rust parses as an f32 field value.
    s = f'{float(v):.7f}'.rstrip('0').rstrip('.')
    if '.' not in s:
        s += '.0'
    return s

lines = []
lines.append('//! Real LUMON catalog snapshot exported from Cloudflare D1 (`pymhubdb`).')
lines.append('//! Source tables: `category` (18 root sectors), `business` (active + listed,')
lines.append('//! excluding the `Demo` business), `product` (active, with descriptions and')
lines.append('//! `product_option_group` / `product_option` rows).')
lines.append('//! Images are the real `/files/:id` uploads, resized and bundled in `assets/photos/`.')
lines.append('//! Regenerate this file when the D1 catalog changes; do not hand-edit values.')
lines.append('')
lines.append('pub struct Category {')
lines.append("    pub name: &'static str,")
lines.append("    pub image: Option<&'static [u8]>,")
lines.append('}')
lines.append('')
lines.append('pub const CATEGORIES: &[Category] = &[')
for c in cats:
    slug = c['slug']
    if slug in cat_files:
        lines.append(
            f'    Category {{ name: "{esc(c["name"])}", '
            f'image: Some(include_bytes!("../assets/photos/categories/{cat_files[slug]}.webp")) }},')
    else:
        lines.append(f'    Category {{ name: "{esc(c["name"])}", image: None }},')
lines.append('];')
lines.append('')
lines.append('pub struct Business {')
lines.append("    pub name: &'static str,")
lines.append("    pub city: &'static str,")
lines.append("    pub category: &'static str,")
lines.append('    pub prep_minutes: u32,')
lines.append('    pub rating: f32,')
lines.append('    pub rating_count: u32,')
lines.append("    pub image: &'static [u8],")
lines.append("    pub address: &'static str,")
lines.append('    pub lat: f32,')
lines.append('    pub lng: f32,')
lines.append('}')
lines.append('')
lines.append('pub const BUSINESSES: &[Business] = &[')
for i, b in enumerate(businesses):
    lines.append(
        f'    Business {{ name: "{esc(b["name"])}", city: "{esc(b["city"])}", category: "{esc(b["cat"])}", '
        f'prep_minutes: {int(b["prep_time_minutes"])}, rating: {f32(b["rating_avg"])}, '
        f'rating_count: {int(b["rating_count"])}, '
        f'image: include_bytes!("../assets/photos/businesses/b{i}.webp"), '
        f'address: "{esc(b["line1"])}", lat: {f32(b["lat"])}, lng: {f32(b["lng"])} }},')
lines.append('];')
lines.append('')
lines.append('pub struct OptionChoice {')
lines.append("    pub name: &'static str,")
lines.append('    pub delta: i64,')
lines.append('}')
lines.append('')
lines.append('pub struct OptionGroup {')
lines.append("    pub name: &'static str,")
lines.append('    pub required: bool,')
lines.append('    pub multi: bool,')
lines.append('    pub max: usize,')
lines.append("    pub choices: &'static [OptionChoice],")
lines.append('}')
lines.append('')
lines.append('pub struct Product {')
lines.append("    pub name: &'static str,")
lines.append("    pub description: &'static str,")
lines.append('    pub price: i64,')
lines.append("    pub business: &'static str,")
lines.append("    pub category: &'static str,")
lines.append("    pub sector: &'static str,")
lines.append("    pub options: &'static [OptionGroup],")
lines.append("    pub image: &'static [u8],")
lines.append('}')
lines.append('')
lines.append('pub const PRODUCTS: &[Product] = &[')
for i, p in enumerate(products):
    bname = p['business']
    if bname not in biz_idx:
        raise SystemExit(f'unknown business for product {p["name"]!r}: {bname!r}')
    mcat = p['cat'] or ''
    glist = groups_by_product.get(p['id'], [])
    if glist:
        parts = []
        for g in glist:
            choices = opts_by_group.get(g['id'], [])
            ch = ', '.join(
                f'OptionChoice {{ name: "{esc(o["name"])}", delta: {int(o["price_delta_minor"])} }}'
                for o in choices)
            parts.append(
                f'OptionGroup {{ name: "{esc(g["name"])}", required: {"true" if g["is_required"] else "false"}, '
                f'multi: {"true" if g["kind"] == "MULTI" else "false"}, max: {int(g["max_select"])}, '
                f'choices: &[{ch}] }}')
        options_rs = '&[' + ', '.join(parts) + ']'
    else:
        options_rs = '&[]'
    lines.append(
        f'    Product {{ name: "{esc(p["name"])}", description: "{esc(p["description"])}", '
        f'price: {int(p["price_minor"])}, business: "{esc(bname)}", category: "{esc(mcat)}", '
        f'sector: "Comida y Bebidas", options: {options_rs}, '
        f'image: include_bytes!("../assets/photos/products/p{i:02d}.webp") }},')
lines.append('];')

open(DESK + '/src/catalog.rs', 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')
print('wrote catalog.rs:', len(cats), 'categories,', len(businesses), 'businesses,', len(products), 'products,',
      sum(1 for p in products if groups_by_product.get(p['id'])), 'with options')
