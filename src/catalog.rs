//! LUMON catalog snapshot exported from a catalog data export.
//! Source tables: `category` (18 root sectors), `business` (active + listed,
//! excluding the `Demo` business), `product` (active, with descriptions and
//! `product_option_group` / `product_option` rows).
//! Images are the real `/files/:id` uploads, resized and bundled in `assets/photos/`.
//! Regenerate this file when the catalog export changes; do not hand-edit values.

pub struct Category {
    pub name: &'static str,
    pub image: Option<&'static [u8]>,
}

pub const CATEGORIES: &[Category] = &[
    Category { name: "Comida y Bebidas", image: Some(include_bytes!("../assets/photos/categories/food-beverage.webp")) },
    Category { name: "Ropa y Moda", image: Some(include_bytes!("../assets/photos/categories/clothing-fashion.webp")) },
    Category { name: "Electrónica y Tecnología", image: Some(include_bytes!("../assets/photos/categories/electronics-technology.webp")) },
    Category { name: "Hogar, Muebles y Decoración", image: Some(include_bytes!("../assets/photos/categories/home-furniture-decor.webp")) },
    Category { name: "Belleza, Salud y Cuidado Personal", image: Some(include_bytes!("../assets/photos/categories/beauty-health-personal-care.webp")) },
    Category { name: "Deportes, Aire Libre y Recreación", image: Some(include_bytes!("../assets/photos/categories/sports-outdoors-recreation.webp")) },
    Category { name: "Automotriz", image: Some(include_bytes!("../assets/photos/categories/automotive.webp")) },
    Category { name: "Juguetes, Pasatiempos y Coleccionables", image: Some(include_bytes!("../assets/photos/categories/toys-hobbies-collectibles.webp")) },
    Category { name: "Libros, Medios y Entretenimiento", image: Some(include_bytes!("../assets/photos/categories/books-media-entertainment.webp")) },
    Category { name: "Mascotas: Productos y Servicios", image: Some(include_bytes!("../assets/photos/categories/pet-supplies-services.webp")) },
    Category { name: "Jardín, DIY y Mejoras del Hogar", image: None },
    Category { name: "Oficina, Papelería y Suministros", image: None },
    Category { name: "Joyería, Relojes y Lujo", image: None },
    Category { name: "Viajes, Hotelería y Turismo", image: None },
    Category { name: "Servicios Financieros y Seguros", image: None },
    Category { name: "Educación y Capacitación", image: None },
    Category { name: "Agro, Industria y B2B", image: None },
    Category { name: "Varios y Especialidad", image: None },
];

pub struct Business {
    pub name: &'static str,
    pub city: &'static str,
    pub category: &'static str,
    pub prep_minutes: u32,
    pub rating: f32,
    pub rating_count: u32,
    pub image: &'static [u8],
    pub address: &'static str,
    pub lat: f32,
    pub lng: f32,
}

pub const SNAPSHOT_BUSINESSES: &[Business] = &[
    Business { name: "Adictooss Food", city: "Limón", category: "Restaurantes", prep_minutes: 25, rating: 5.0, rating_count: 3, image: include_bytes!("../assets/photos/businesses/b0.webp"), address: "Avenida Delfín 471", lat: 9.9977537, lng: -83.0479545 },
    Business { name: "Creaciones Roxi", city: "Limón", category: "Bebidas", prep_minutes: 25, rating: 5.0, rating_count: 1, image: include_bytes!("../assets/photos/businesses/b1.webp"), address: "XXR8+9GC", lat: 9.9913897, lng: -83.0348245 },
    Business { name: "Mr. Sabor", city: "Limón", category: "Restaurantes", prep_minutes: 25, rating: 5.0, rating_count: 1, image: include_bytes!("../assets/photos/businesses/b2.webp"), address: "XXG6+P25", lat: 9.9766767, lng: -83.0410822 },
    Business { name: "Panadería y cafetería BM", city: "Limón", category: "Café y cafeterías", prep_minutes: 25, rating: 5.0, rating_count: 1, image: include_bytes!("../assets/photos/businesses/b3.webp"), address: "XWQW+G94", lat: 9.9888572, lng: -83.0539052 },
    Business { name: "Pollo Kerrico", city: "Limón", category: "Restaurantes", prep_minutes: 25, rating: 5.0, rating_count: 2, image: include_bytes!("../assets/photos/businesses/b4.webp"), address: "XXV9+63C", lat: 9.9932252, lng: -83.0324246 },
    Business { name: "Sweet's & Fast Food", city: "Limón", category: "Restaurantes", prep_minutes: 25, rating: 5.0, rating_count: 1, image: include_bytes!("../assets/photos/businesses/b5.webp"), address: "Limoncito de la cancha de futbol 100metros al oeste departamento de leones grandes", lat: 9.9773251, lng: -83.0402945 },
];

pub struct OptionChoice {
    pub name: &'static str,
    pub delta: i64,
}

pub struct OptionGroup {
    pub name: &'static str,
    pub required: bool,
    pub multi: bool,
    pub max: usize,
    pub choices: &'static [OptionChoice],
}

pub struct Product {
    pub name: &'static str,
    pub description: &'static str,
    pub price: i64,
    pub business: &'static str,
    pub category: &'static str,
    pub sector: &'static str,
    pub options: &'static [OptionGroup],
    pub image: &'static [u8],
}

pub const SNAPSHOT_PRODUCTS: &[Product] = &[
    Product { name: "Chicharrones", description: "Chicharrón con patacón o yuca, ensalada, frijoles y salsas. Incluye fresco.", price: 4000, business: "Adictooss Food", category: "Chicharrones", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p00.webp") },
    Product { name: "Fajitas mixtas", description: "Fajitas de pollo y res con ensalada, salsas y opción de patacón o papas. Incluye fresco.", price: 4000, business: "Adictooss Food", category: "Fajitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p01.webp") },
    Product { name: "Nachos", description: "Nachos con frijoles, carne desmechada, lechuga, pico de gallo y salsas. Incluye fresco.", price: 3500, business: "Adictooss Food", category: "Nachos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p02.webp") },
    Product { name: "Papanacho", description: "Papas con carne desmechada, frijoles, lechuga, pico de gallo, queso y salsas. Incluye fresco.", price: 3500, business: "Adictooss Food", category: "Papas fritas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p03.webp") },
    Product { name: "Papas Adictooss", description: "Papas con salchicha, chicharrón, tocino, queso mozzarella y salsas. Incluye fresco.", price: 4000, business: "Adictooss Food", category: "Salchipapas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p04.webp") },
    Product { name: "Papas Atlantis", description: "Papas con lomito, camarones al ajillo, tocino, queso mozzarella y salsas. Incluye fresco.", price: 6000, business: "Adictooss Food", category: "Papas fritas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p05.webp") },
    Product { name: "Patacón con salchichon", description: "Patacones con salchichón frito o en salsa y salsas de la casa. Incluye fresco.", price: 3000, business: "Adictooss Food", category: "Patacones", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p06.webp") },
    Product { name: "Patacón jumbo", description: "Patacón XL con frijoles, carne desmechada, lechuga, pico de gallo, salsas, tortillas y papas. Incluye fresco.", price: 3500, business: "Adictooss Food", category: "Patacones", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p07.webp") },
    Product { name: "Salchipapa Grande", description: "Papas fritas con salchicha y salsas de la casa. Incluye fresco.", price: 3000, business: "Adictooss Food", category: "Salchipapas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p08.webp") },
    Product { name: "Salchipapa pequeña", description: "Papas fritas con salchicha y salsas de la casa. Incluye fresco.", price: 1500, business: "Adictooss Food", category: "Salchipapas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p09.webp") },
    Product { name: "Tabla Grande", description: "Patacón, nachos, yuca, papas, frijoles, pico de gallo, ensalada, fajitas mixtas, salchichón, chicharrón, dedos de pescado, alitas, chorizo y salsas. Incluye fresco.", price: 22000, business: "Adictooss Food", category: "Entradas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p10.webp") },
    Product { name: "Tacos", description: "Tacos con carne desmechada, repollo y salsas, acompañados de papas. Incluye fresco.", price: 3500, business: "Adictooss Food", category: "Tacos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p11.webp") },
    Product { name: "Batido verde", description: "", price: 1600, business: "Creaciones Roxi", category: "Smoothies", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p12.webp") },
    Product { name: "Chamoyada de Mango", description: "Delicioso Batido de mango con trocitos de mango ,chamoy ,salsa Valentina y Tajín , acompañado de pajilla de Tajín", price: 2300, business: "Creaciones Roxi", category: "Chamoyadas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p13.webp") },
    Product { name: "Chamoyada de fresa", description: "", price: 2300, business: "Creaciones Roxi", category: "Chamoyadas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p14.webp") },
    Product { name: "Frappé de chocolate", description: "", price: 2500, business: "Creaciones Roxi", category: "Frappés", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p15.webp") },
    Product { name: "Frappé de oreo", description: "Delicioso Batido de galleta oreo y chocolate", price: 2500, business: "Creaciones Roxi", category: "Frappés", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p16.webp") },
    Product { name: "Granizado de fresa", description: "", price: 2000, business: "Creaciones Roxi", category: "Granizados", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p17.webp") },
    Product { name: "Maracumango", description: "", price: 2000, business: "Creaciones Roxi", category: "Granizados", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p18.webp") },
    Product { name: "Minidonas", description: "Minidonas cubiertas de leche condensada cocina y dulce de leche \nCon topping de maní y masmelos", price: 1500, business: "Creaciones Roxi", category: "Minidonas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p19.webp") },
    Product { name: "Smoothie mango y piña", description: "", price: 1300, business: "Creaciones Roxi", category: "Smoothies", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p20.webp") },
    Product { name: "Smothies de sandía con limón", description: "Delicioso Batido de sandía con limón sabroso y refrescante", price: 1300, business: "Creaciones Roxi", category: "Smoothies", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p21.webp") },
    Product { name: "Smothies fresa-piña", description: "Delicioso batido de fresa y piña natural", price: 1300, business: "Creaciones Roxi", category: "Smoothies", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p22.webp") },
    Product { name: "Chocobanano", description: "", price: 1000, business: "Mr. Sabor", category: "Chocobanano", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p23.webp") },
    Product { name: "Churros enteros", description: "", price: 1000, business: "Mr. Sabor", category: "Churros", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p24.webp") },
    Product { name: "Hamburguesa con papas fritas", description: "", price: 2500, business: "Mr. Sabor", category: "Hamburguesas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p25.webp") },
    Product { name: "Orden de chicharrones", description: "", price: 4500, business: "Mr. Sabor", category: "Chicharrones", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p26.webp") },
    Product { name: "Papanachos", description: "", price: 3500, business: "Mr. Sabor", category: "Papas fritas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p27.webp") },
    Product { name: "Papas M.r Antojo", description: "", price: 3500, business: "Mr. Sabor", category: "Papas fritas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p28.webp") },
    Product { name: "Pataconacho", description: "Crujientes patacones, carne mechada, lechuga fresca y pico de gallo.", price: 3500, business: "Mr. Sabor", category: "Patacones", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p29.webp") },
    Product { name: "Puntas de ala con BBQ", description: "", price: 3500, business: "Mr. Sabor", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p30.webp") },
    Product { name: "Puntas de ala con salsa Buffalo", description: "", price: 3500, business: "Mr. Sabor", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p31.webp") },
    Product { name: "Puntas fritas", description: "5 por 1000", price: 1000, business: "Mr. Sabor", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p32.webp") },
    Product { name: "Salchipapa pequeña", description: "", price: 1500, business: "Mr. Sabor", category: "Salchipapas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p33.webp") },
    Product { name: "Taco doble con papas fritas", description: "", price: 2500, business: "Mr. Sabor", category: "Tacos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p34.webp") },
    Product { name: "Baguette", description: "", price: 800, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[OptionGroup { name: "Baguette", required: false, multi: false, max: 1, choices: &[OptionChoice { name: "Con queso", delta: 0 }, OptionChoice { name: "Sin queso", delta: 0 }] }], image: include_bytes!("../assets/photos/products/p35.webp") },
    Product { name: "Bebida Caliente Grande", description: "", price: 1850, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[OptionGroup { name: "Opción de bebida grande", required: false, multi: false, max: 1, choices: &[OptionChoice { name: "Capuccino", delta: 0 }, OptionChoice { name: "Mocaccino", delta: 0 }, OptionChoice { name: "Chocolate", delta: 0 }, OptionChoice { name: "Late vainilla", delta: 0 }, OptionChoice { name: "Cafe con leche", delta: 0 }] }], image: include_bytes!("../assets/photos/products/p36.webp") },
    Product { name: "Bebida Caliente pequeña", description: "", price: 1600, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[OptionGroup { name: "Opción de bebida pequeña", required: false, multi: false, max: 1, choices: &[OptionChoice { name: "Capuccino", delta: 0 }, OptionChoice { name: "Mocaccino", delta: 0 }, OptionChoice { name: "Café con leche", delta: 0 }, OptionChoice { name: "Chocolate", delta: 0 }, OptionChoice { name: "Late vainilla", delta: 0 }] }], image: include_bytes!("../assets/photos/products/p37.webp") },
    Product { name: "Bonete", description: "", price: 150, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p38.webp") },
    Product { name: "Budín", description: "", price: 1000, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p39.webp") },
    Product { name: "Enchiladas", description: "", price: 1000, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p40.webp") },
    Product { name: "Manita de pan", description: "", price: 800, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[OptionGroup { name: "Manita", required: false, multi: false, max: 1, choices: &[OptionChoice { name: "Con queso", delta: 0 }, OptionChoice { name: "Sin queso", delta: 0 }] }], image: include_bytes!("../assets/photos/products/p41.webp") },
    Product { name: "Sandwich", description: "Elige el sandwich de tu preferencia.\n\n- Pan, salsas, queso y proteína", price: 1600, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[OptionGroup { name: "Sandwich proteínas", required: true, multi: false, max: 1, choices: &[OptionChoice { name: "Jamón", delta: 0 }, OptionChoice { name: "Pollo", delta: 400 }, OptionChoice { name: "Carne", delta: 900 }, OptionChoice { name: "Mixto", delta: 600 }] }], image: include_bytes!("../assets/photos/products/p42.webp") },
    Product { name: "Tamal asado", description: "", price: 1000, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p43.webp") },
    Product { name: "Trenza", description: "", price: 1200, business: "Panadería y cafetería BM", category: "Café y cafeterías", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p44.webp") },
    Product { name: "10 piezas de pollo", description: "", price: 9400, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p45.webp") },
    Product { name: "12 piezas de pollo frito", description: "12 piezas de pollo frito\n\n- 8 unidades de tortiricas", price: 11000, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p46.webp") },
    Product { name: "2 piezas (Muslo y cadera)", description: "- Tortilla", price: 2150, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p47.webp") },
    Product { name: "2 piezas (Pechuga y Ala)", description: "Tortilla", price: 2500, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p48.webp") },
    Product { name: "4 piezas de pollo", description: "", price: 4100, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p49.webp") },
    Product { name: "6 piezas de pollo", description: "", price: 5950, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p50.webp") },
    Product { name: "8 piezas de pollo", description: "", price: 7600, business: "Pollo Kerrico", category: "Pollo y alitas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p51.webp") },
    Product { name: "Combo #1 personal", description: "Combo #1 personal cadera muslo, papas y refresco 600ml", price: 3950, business: "Pollo Kerrico", category: "Combos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p52.webp") },
    Product { name: "Combo Familiar #1", description: "8 piezas \n1 coca cola 2.5l", price: 9300, business: "Pollo Kerrico", category: "Combos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p53.webp") },
    Product { name: "Combo familiar #2", description: "- 4 piezas una de cada una, tortirricas, coca cola 2.5l", price: 5950, business: "Pollo Kerrico", category: "Combos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p54.webp") },
    Product { name: "Combo familiar #3", description: "8 piezas \n1 papa grande \n1 paq de tortillas \n1 coca cola 2.5l", price: 11250, business: "Pollo Kerrico", category: "Combos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p55.webp") },
    Product { name: "Combo familiar #4", description: "10 piezas \n2 papas grandes \n1 paq de tortillas fritas\n1 coca cola 2.5 L", price: 13775, business: "Pollo Kerrico", category: "Combos", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p56.webp") },
    Product { name: "Ensalada Pequeña", description: "Dejar nota de la ensalada que deseas", price: 700, business: "Pollo Kerrico", category: "Ensaladas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p57.webp") },
    Product { name: "Papas fritas grandes", description: "", price: 1700, business: "Pollo Kerrico", category: "Papas fritas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p58.webp") },
    Product { name: "Papas fritas pequeñas", description: "", price: 1300, business: "Pollo Kerrico", category: "Papas fritas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p59.webp") },
    Product { name: "Banana Split", description: "", price: 2500, business: "Sweet's & Fast Food", category: "Banana split", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p60.webp") },
    Product { name: "Canasta de galleta", description: "", price: 1600, business: "Sweet's & Fast Food", category: "Postres", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p61.webp") },
    Product { name: "Crepa con fruta", description: "", price: 3500, business: "Sweet's & Fast Food", category: "Crepas y waffles", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p62.webp") },
    Product { name: "Crepa sencilla", description: "No incluye fruta", price: 3000, business: "Sweet's & Fast Food", category: "Crepas y waffles", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p63.webp") },
    Product { name: "Ensalada de frutas", description: "", price: 3500, business: "Sweet's & Fast Food", category: "Ensalada de frutas", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p64.webp") },
    Product { name: "Gelatina Bomba", description: "", price: 2500, business: "Sweet's & Fast Food", category: "Postres", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p65.webp") },
    Product { name: "Rollitos de crepa", description: "", price: 3500, business: "Sweet's & Fast Food", category: "Crepas y waffles", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p66.webp") },
    Product { name: "Salpi Helado", description: "", price: 2500, business: "Sweet's & Fast Food", category: "Helados", sector: "Comida y Bebidas", options: &[], image: include_bytes!("../assets/photos/products/p67.webp") },
];

// ---------------------------------------------------------------------------
// Runtime catalog overlay
//
// The bundled snapshot above stays immutable. Merchants can create their own
// local businesses and products; those are appended here so every Cliente
// surface (home, Explorar, storefront, search, product window, cart, checkout
// and orders) sees and can buy them through the same catalog indices.
// ---------------------------------------------------------------------------

use std::cell::RefCell;

struct RuntimeCatalog {
    businesses: &'static [Business],
    products: &'static [Product],
    business_images: Vec<Option<String>>,
    product_images: Vec<Option<String>>,
    revision: u64,
}

thread_local! {
    static RUNTIME: RefCell<RuntimeCatalog> = const {
        RefCell::new(RuntimeCatalog {
            businesses: SNAPSHOT_BUSINESSES,
            products: SNAPSHOT_PRODUCTS,
            business_images: Vec::new(),
            product_images: Vec::new(),
            revision: 0,
        })
    };
}

/// Unified businesses: bundled snapshot plus local merchant businesses.
pub fn businesses() -> &'static [Business] {
    RUNTIME.with(|cell| cell.borrow().businesses)
}

/// Unified products: bundled snapshot plus available local merchant products.
pub fn products() -> &'static [Product] {
    RUNTIME.with(|cell| cell.borrow().products)
}

/// Monotonic catalog revision; indexes rebuild when this changes.
pub fn revision() -> u64 {
    RUNTIME.with(|cell| cell.borrow().revision)
}

/// Remote image URL for a runtime business, when one was loaded from the API.
pub fn business_image_url(idx: usize) -> Option<String> {
    RUNTIME.with(|cell| cell.borrow().business_images.get(idx).cloned().flatten())
}

/// Remote image URL for a runtime product, when one was loaded from the API.
pub fn product_image_url(idx: usize) -> Option<String> {
    RUNTIME.with(|cell| cell.borrow().product_images.get(idx).cloned().flatten())
}

pub struct LocalBusinessInput {
    pub name: String,
    pub category: String,
    pub address: String,
    pub prep_minutes: u32,
    pub rating_avg: f32,
    pub rating_count: u32,
    pub lat: f32,
    pub lng: f32,
    pub image_url: Option<String>,
}

pub struct LocalProductInput {
    pub name: String,
    pub description: String,
    pub price: i64,
    pub business: String,
    pub category: String,
    pub image_url: Option<String>,
}

/// Replace the local overlay and rebuild the unified catalog. Existing
/// snapshot indices (0..SNAPSHOT_PRODUCTS.len()) never move.
pub fn set_local(businesses_in: &[LocalBusinessInput], products_in: &[LocalProductInput]) {
    let mut all_businesses: Vec<Business> = SNAPSHOT_BUSINESSES
        .iter()
        .map(|b| Business {
            name: b.name,
            city: b.city,
            category: b.category,
            prep_minutes: b.prep_minutes,
            rating: b.rating,
            rating_count: b.rating_count,
            image: b.image,
            address: b.address,
            lat: b.lat,
            lng: b.lng,
        })
        .collect();
    for b in businesses_in {
        all_businesses.push(Business {
            name: Box::leak(b.name.clone().into_boxed_str()),
            city: "Limón",
            category: Box::leak(b.category.clone().into_boxed_str()),
            prep_minutes: b.prep_minutes,
            rating: b.rating_avg,
            rating_count: b.rating_count,
            image: &[],
            address: Box::leak(b.address.clone().into_boxed_str()),
            lat: b.lat,
            lng: b.lng,
        });
    }

    let mut all_products: Vec<Product> = SNAPSHOT_PRODUCTS
        .iter()
        .map(|p| Product {
            name: p.name,
            description: p.description,
            price: p.price,
            business: p.business,
            category: p.category,
            sector: p.sector,
            options: p.options,
            image: p.image,
        })
        .collect();
    for p in products_in {
        all_products.push(Product {
            name: Box::leak(p.name.clone().into_boxed_str()),
            description: Box::leak(p.description.clone().into_boxed_str()),
            price: p.price,
            business: Box::leak(p.business.clone().into_boxed_str()),
            category: Box::leak(p.category.clone().into_boxed_str()),
            sector: "Varios y Especialidad",
            options: &[],
            image: &[],
        });
    }

    let businesses: &'static [Business] = Box::leak(all_businesses.into_boxed_slice());
    let products: &'static [Product] = Box::leak(all_products.into_boxed_slice());
    let mut business_images: Vec<Option<String>> =
        vec![None; SNAPSHOT_BUSINESSES.len() + businesses_in.len()];
    for (i, b) in businesses_in.iter().enumerate() {
        business_images[SNAPSHOT_BUSINESSES.len() + i] =
            b.image_url.clone().filter(|u| !u.trim().is_empty());
    }
    let mut product_images: Vec<Option<String>> =
        vec![None; SNAPSHOT_PRODUCTS.len() + products_in.len()];
    for (i, p) in products_in.iter().enumerate() {
        product_images[SNAPSHOT_PRODUCTS.len() + i] =
            p.image_url.clone().filter(|u| !u.trim().is_empty());
    }
    RUNTIME.with(|cell| {
        let mut catalog = cell.borrow_mut();
        catalog.businesses = businesses;
        catalog.products = products;
        catalog.business_images = business_images;
        catalog.product_images = product_images;
        catalog.revision += 1;
    });
}
