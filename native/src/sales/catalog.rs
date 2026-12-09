//! Adaptador de demostración explícito. Estos productos no provienen de la base real.
#[derive(Clone, Debug, PartialEq)]
pub struct DemoProduct {
    pub id: i32,
    pub barcode: &'static str,
    pub name: &'static str,
    pub presentation: &'static str,
    pub category: &'static str,
    pub price: i64,
    pub fractional: bool,
}

pub const PRODUCTS: &[DemoProduct] = &[
    DemoProduct {
        id: 1,
        barcode: "1001",
        name: "Arroz",
        presentation: "Bolsa 1 kg",
        category: "Despensa",
        price: 1490,
        fractional: false,
    },
    DemoProduct {
        id: 2,
        barcode: "1002",
        name: "Tallarines",
        presentation: "Paquete 400 g",
        category: "Despensa",
        price: 990,
        fractional: false,
    },
    DemoProduct {
        id: 3,
        barcode: "1003",
        name: "Leche",
        presentation: "Caja 1 litro",
        category: "Bebidas",
        price: 1190,
        fractional: false,
    },
    DemoProduct {
        id: 4,
        barcode: "1004",
        name: "Agua mineral",
        presentation: "Botella 1,5 litros",
        category: "Bebidas",
        price: 890,
        fractional: false,
    },
    DemoProduct {
        id: 5,
        barcode: "1005",
        name: "Plátanos",
        presentation: "A granel · por kg",
        category: "Frescos",
        price: 1690,
        fractional: true,
    },
    DemoProduct {
        id: 6,
        barcode: "1006",
        name: "Pan corriente",
        presentation: "A granel · por kg",
        category: "Frescos",
        price: 2190,
        fractional: true,
    },
    DemoProduct {
        id: 7,
        barcode: "1007",
        name: "Arroz",
        presentation: "Bolsa 500 g",
        category: "Despensa",
        price: 850,
        fractional: false,
    },
    DemoProduct {
        id: 8,
        barcode: "001008",
        name: "Aceite",
        presentation: "Botella 900 ml",
        category: "Despensa",
        price: 2490,
        fractional: false,
    },
];

pub fn product(id: i32) -> Result<&'static DemoProduct, String> {
    PRODUCTS
        .iter()
        .find(|product| product.id == id)
        .ok_or_else(|| "El producto no está disponible en la demostración.".into())
}

fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| match ch {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

pub fn search(query: &str, category: &str) -> Vec<&'static DemoProduct> {
    let query = fold(query.trim());
    PRODUCTS
        .iter()
        .filter(|product| {
            (category.is_empty() || product.category == category)
                && (query.is_empty()
                    || product.barcode == query
                    || fold(product.name).contains(&query)
                    || fold(product.presentation).contains(&query))
        })
        .collect()
}

pub fn exact_barcode(code: &str) -> Option<&'static DemoProduct> {
    PRODUCTS
        .iter()
        .find(|product| product.barcode == code.trim())
}
