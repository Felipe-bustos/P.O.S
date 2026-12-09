use super::{
    catalog::{self, DemoProduct},
    MAX_AMOUNT,
};

#[derive(Clone, Debug, PartialEq)]
pub enum CatalogSource {
    Real,
    Demo,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CartProduct {
    pub id: i64,
    pub source: CatalogSource,
    pub barcode: String,
    pub name: String,
    pub presentation: String,
    pub price: i64,
    pub fractional: bool,
}

impl From<&DemoProduct> for CartProduct {
    fn from(product: &DemoProduct) -> Self {
        Self {
            id: i64::from(product.id),
            source: CatalogSource::Demo,
            barcode: product.barcode.into(),
            name: product.name.into(),
            presentation: product.presentation.into(),
            price: product.price,
            fractional: product.fractional,
        }
    }
}

impl From<&crate::product_repository::BarcodeMatch> for CartProduct {
    fn from(found: &crate::product_repository::BarcodeMatch) -> Self {
        Self {
            id: found.detail.id,
            source: CatalogSource::Real,
            barcode: found.detail.barcode.clone(),
            name: found.product.name.clone(),
            presentation: found.detail.presentation.clone(),
            price: found.unit_price,
            fractional: false, // No hay regla comercial de fraccionamiento en el contrato actual.
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: i32,
    pub product: CartProduct,
    pub quantity: i64, // Milésimas de unidad o de kilogramo, nunca coma flotante.
    pub discount: i64, // Descuento fijo en pesos sobre toda la línea.
}

impl Line {
    pub fn gross(&self) -> i64 {
        (self.quantity * self.product.price + 500) / 1000
    }
    pub fn total(&self) -> i64 {
        self.gross() - self.discount
    }
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Cart {
    pub lines: Vec<Line>,
    pub general_discount: i64,
    next_id: i32,
}

impl Cart {
    pub fn subtotal(&self) -> i64 {
        self.lines.iter().map(Line::gross).sum()
    }
    pub fn line_discounts(&self) -> i64 {
        self.lines.iter().map(|line| line.discount).sum()
    }
    pub fn total(&self) -> i64 {
        self.subtotal() - self.line_discounts() - self.general_discount
    }
    pub fn line(&self, id: i32) -> Result<&Line, String> {
        self.lines
            .iter()
            .find(|line| line.id == id)
            .ok_or_else(|| "Selecciona un producto de la compra.".into())
    }

    fn validate(&self) -> Result<(), String> {
        for line in &self.lines {
            if line.quantity <= 0 || line.quantity > 999_999_000 {
                return Err("La cantidad debe ser mayor que cero y no superar 999999.".into());
            }
            if !line.product.fractional && line.quantity % 1000 != 0 {
                return Err("Esta presentación se vende por unidades enteras.".into());
            }
            if line.discount < 0 || line.discount > line.gross() {
                return Err("El descuento de la línea no puede superar su importe.".into());
            }
        }
        if self.subtotal() > MAX_AMOUNT {
            return Err("La compra supera el máximo de esta simulación.".into());
        }
        if self.general_discount < 0
            || self.general_discount > self.subtotal() - self.line_discounts()
        {
            return Err("Reduce el descuento general: supera el importe de la compra.".into());
        }
        Ok(())
    }

    pub fn add(&mut self, product_id: i32) -> Result<i32, String> {
        let product = catalog::product(product_id)?;
        self.add_product(product.into())
    }

    pub fn add_product(&mut self, product: CartProduct) -> Result<i32, String> {
        if product.id <= 0 || product.price <= 0 || product.price > MAX_AMOUNT {
            return Err(
                "El producto debe tener un precio válido mayor que cero para agregarlo.".into(),
            );
        }
        if self
            .lines
            .iter()
            .any(|line| line.product.source != product.source)
        {
            return Err(
                "No se pueden mezclar productos reales y de demostración en la misma compra."
                    .into(),
            );
        }
        let mut next = self.clone();
        let id = if let Some(line) = next.lines.iter_mut().find(|line| {
            line.product.id == product.id
                && line.product.source == product.source
                && line.product.price == product.price
                && line.discount == 0
        }) {
            line.quantity += 1000;
            line.id
        } else {
            if next.lines.len() >= 200 {
                return Err("Esta simulación permite hasta 200 líneas.".into());
            }
            next.next_id += 1;
            next.lines.push(Line {
                id: next.next_id,
                product,
                quantity: 1000,
                discount: 0,
            });
            next.next_id
        };
        next.validate()?;
        *self = next;
        Ok(id)
    }

    pub fn edit(&mut self, id: i32, quantity: i64, discount: i64) -> Result<(), String> {
        let mut next = self.clone();
        let line = next
            .lines
            .iter_mut()
            .find(|line| line.id == id)
            .ok_or("Selecciona un producto de la compra.")?;
        line.quantity = quantity;
        line.discount = discount;
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub fn change(&mut self, id: i32, delta: i32) -> Result<(), String> {
        let line = self.line(id)?;
        self.edit(id, line.quantity + i64::from(delta) * 1000, line.discount)
    }

    pub fn remove(&mut self, id: i32) -> Result<(), String> {
        self.line(id)?;
        let mut next = self.clone();
        next.lines.retain(|line| line.id != id);
        if next.lines.is_empty() {
            next.general_discount = 0;
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub fn discount(&mut self, discount: i64) -> Result<(), String> {
        let mut next = self.clone();
        next.general_discount = discount;
        next.validate()?;
        *self = next;
        Ok(())
    }
}

pub fn parse_quantity(text: &str) -> Result<i64, String> {
    let normalized = text.trim().replace(',', ".");
    let mut parts = normalized.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next().unwrap_or("");
    if parts.next().is_some()
        || whole.is_empty()
        || fraction.len() > 3
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("Escribe una cantidad positiva con hasta tres decimales.".into());
    }
    let whole: i64 = whole
        .parse()
        .map_err(|_| "La cantidad es demasiado grande.")?;
    if whole > 999_999 {
        return Err("La cantidad máxima es 999999.".into());
    }
    let fraction: i64 = format!("{fraction:0<3}")
        .parse()
        .map_err(|_| "Cantidad inválida.")?;
    let value = whole * 1000 + fraction;
    if value == 0 || value > 999_999_000 {
        return Err("La cantidad debe ser mayor que cero y no superar 999999.".into());
    }
    Ok(value)
}

pub fn quantity_text(quantity: i64) -> String {
    if quantity % 1000 == 0 {
        return (quantity / 1000).to_string();
    }
    format!("{},{:03}", quantity / 1000, quantity % 1000)
        .trim_end_matches('0')
        .to_owned()
}
