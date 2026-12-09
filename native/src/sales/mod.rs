//! Estado de presentación de ventas simuladas. Sin acceso a SQLite ni comandos de almacenamiento.
pub mod cart;
pub mod catalog;
pub mod payments;
pub mod presenter;
#[cfg(test)]
mod tests;

pub const MAX_AMOUNT: i64 = 999_999_999;

pub fn pesos(value: i64) -> String {
    let digits = value.to_string();
    let mut result = String::from("$ ");
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            result.push('.');
        }
        result.push(digit);
    }
    result
}

pub fn parse_pesos(text: &str) -> Result<i64, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(0);
    }
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("Escribe pesos enteros sin puntos, comas ni signos.".into());
    }
    let value: i64 = text.parse().map_err(|_| "El monto es demasiado grande.")?;
    if value > MAX_AMOUNT {
        return Err("El monto supera el máximo de esta simulación.".into());
    }
    Ok(value)
}
