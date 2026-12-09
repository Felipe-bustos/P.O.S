use super::LabResult;
pub const MAX_MONEY: u64 = 999_999_999;
pub const MAX_ITEMS: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub struct Emitter {
    pub trade_name: String,
    pub legal_name: String,
    pub rut: String,
    pub business: String,
    pub address: String,
    pub commune: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub name: String,
    pub quantity: u64, // Milésimas; importes siempre en pesos enteros.
    pub price: u64,
    pub discount: u64,
    pub declared_total: u64,
}

impl Item {
    pub fn gross(&self) -> LabResult<u64> {
        self.quantity
            .checked_mul(self.price)
            .and_then(|amount| amount.checked_add(500))
            .map(|amount| amount / 1000)
            .filter(|&amount| amount <= MAX_MONEY)
            .ok_or_else(|| "El importe de una línea excede el límite experimental.".into())
    }
    pub fn total(&self) -> LabResult<u64> {
        self.gross()?
            .checked_sub(self.discount)
            .ok_or_else(|| "El descuento supera el importe de la línea.".into())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub emitter: Emitter,
    pub folio: u64,
    pub date: String,
    pub items: Vec<Item>,
    pub general_discount: u64,
    pub declared_net: u64,
    pub declared_vat: u64,
    pub declared_total: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Totals {
    pub subtotal: u64,
    pub line_discount: u64,
    pub net: u64,
    pub vat: u64,
    pub total: u64,
}

impl Receipt {
    pub fn from_sale(cart: &crate::sales::cart::Cart, issued: std::time::SystemTime) -> LabResult<Self> {
        let total = u64::try_from(cart.total()).map_err(|_| "El total de la venta no es válido para el PDF.")?;
        if total == 0 || total > MAX_MONEY {
            return Err("La venta debe tener un total válido mayor que cero.".into());
        }
        let timestamp = issued.duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "La fecha del cobro no es válida.")?.as_secs();
        // Fecha del cobro en UTC: aún no existe configuración de zona horaria comercial.
        let days = i64::try_from(timestamp / 86_400).map_err(|_| "Fecha fuera de rango.")?;
        let shifted = days.checked_add(719_468).ok_or("Fecha fuera de rango.")?;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted - era * 146_097;
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_index = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_index + 2) / 5 + 1;
        let month = month_index + if month_index < 10 { 3 } else { -9 };
        let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
        let items = cart.lines.iter().map(|line| {
            Ok(Item {
                name: if line.product.presentation.is_empty() { line.product.name.clone() }
                    else { format!("{} - {}", line.product.name, line.product.presentation) },
                quantity: u64::try_from(line.quantity).map_err(|_| "Cantidad de venta inválida.")?,
                price: u64::try_from(line.product.price).map_err(|_| "Precio de venta inválido.")?,
                discount: u64::try_from(line.discount).map_err(|_| "Descuento de línea inválido.")?,
                declared_total: u64::try_from(line.total()).map_err(|_| "Total de línea inválido.")?,
            })
        }).collect::<LabResult<Vec<_>>>()?;
        let net = (total * 100 + 59) / 119;
        let receipt = Self {
            emitter: Emitter {
                trade_name: "Almacén Local - prueba".into(),
                legal_name: "Emisor no configurado".into(),
                rut: "0-0".into(),
                business: "IVA 19% referencial - datos tributarios no configurados".into(),
                address: "Dirección comercial no configurada".into(),
                commune: String::new(),
            },
            folio: timestamp, // Referencia ficticia; nunca se obtiene ni consume un folio SII.
            date: format!("{year:04}-{month:02}-{day:02} (UTC)"),
            items,
            general_discount: u64::try_from(cart.general_discount).map_err(|_| "Descuento general inválido.")?,
            declared_net: net,
            declared_vat: total - net,
            declared_total: total,
        };
        receipt.totals()?;
        Ok(receipt)
    }

    pub fn totals(&self) -> LabResult<Totals> {
        if self.items.is_empty() || self.items.len() > MAX_ITEMS {
            return Err(format!(
                "El XML debe contener entre 1 y {MAX_ITEMS} productos."
            ));
        }
        let mut subtotal = 0u64;
        let mut line_discount = 0u64;
        for (index, item) in self.items.iter().enumerate() {
            if item.quantity == 0 || item.quantity > 999_999_000 || item.price > MAX_MONEY {
                return Err(format!(
                    "Cantidad o precio inválido en la línea {}.",
                    index + 1
                ));
            }
            let amount = item.total()?;
            if amount != item.declared_total {
                return Err(format!(
                    "MontoItem inconsistente en la línea {}: se calculó {amount}.",
                    index + 1
                ));
            }
            subtotal = subtotal
                .checked_add(item.gross()?)
                .filter(|&value| value <= MAX_MONEY)
                .ok_or("El subtotal supera el límite experimental.")?;
            line_discount += item.discount;
        }
        let total = subtotal
            .checked_sub(line_discount)
            .and_then(|value| value.checked_sub(self.general_discount))
            .filter(|&value| value > 0)
            .ok_or("Descuentos inválidos o total no positivo.")?;
        // Subperfil: todo afecto, precios brutos, IVA 19% incluido; mitad hacia arriba.
        let net = (total * 100 + 59) / 119;
        let vat = total - net;
        if (net, vat, total) != (self.declared_net, self.declared_vat, self.declared_total) {
            return Err(format!(
                "Totales XML inconsistentes: neto {net}, IVA {vat}, total {total}."
            ));
        }
        Ok(Totals {
            subtotal,
            line_discount,
            net,
            vat,
            total,
        })
    }
}

pub fn money(value: u64) -> String {
    let digits = value.to_string();
    let mut text = "$ ".to_owned();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push('.');
        }
        text.push(ch);
    }
    text
}

pub fn quantity(value: u64) -> String {
    if value.is_multiple_of(1000) {
        return (value / 1000).to_string();
    }
    format!("{},{:03}", value / 1000, value % 1000)
        .trim_end_matches('0')
        .into()
}
