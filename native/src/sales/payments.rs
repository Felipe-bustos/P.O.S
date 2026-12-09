use super::{parse_pesos, MAX_AMOUNT};

#[derive(Default, Debug, PartialEq)]
pub struct Payment {
    pub cash: i64,
    pub debit: i64,
    pub credit: i64,
    pub transfer: i64,
    pub received: i64,
}

#[derive(Debug, PartialEq)]
pub struct Balance {
    pub paid: i64,
    pub remaining: i64,
    pub change: i64,
}

impl Payment {
    // Cobro simple: el cliente solo informa lo que entrega. El exceso es vuelto.
    pub fn cash_tender(total: i64, received: &str) -> Result<Self, String> {
        Self::validate_total(total)?;
        let received = parse_pesos(received)?;
        Ok(Self {
            cash: received.min(total),
            received,
            ..Self::default()
        })
    }

    pub fn card_tender(total: i64, credit: bool) -> Result<Self, String> {
        Self::validate_total(total)?;
        Ok(if credit {
            Self {
                credit: total,
                ..Self::default()
            }
        } else {
            Self {
                debit: total,
                ..Self::default()
            }
        })
    }

    fn validate_total(total: i64) -> Result<(), String> {
        if total <= 0 || total > MAX_AMOUNT {
            return Err("La compra debe tener un total mayor que cero para cobrar.".into());
        }
        Ok(())
    }
    pub fn parse(
        cash: &str,
        debit: &str,
        credit: &str,
        transfer: &str,
        received: &str,
    ) -> Result<Self, String> {
        Ok(Self {
            cash: parse_pesos(cash)?,
            debit: parse_pesos(debit)?,
            credit: parse_pesos(credit)?,
            transfer: parse_pesos(transfer)?,
            received: parse_pesos(received)?,
        })
    }

    pub fn balance(&self, total: i64) -> Result<Balance, String> {
        Self::validate_total(total)?;
        if [
            self.cash,
            self.debit,
            self.credit,
            self.transfer,
            self.received,
        ]
        .iter()
        .any(|&amount| !(0..=MAX_AMOUNT).contains(&amount))
        {
            return Err("Los montos de pago no son válidos.".into());
        }
        let paid = self.cash + self.debit + self.credit + self.transfer;
        if paid > total {
            return Err(
                "Los montos aplicados superan el total. Registra el billete en Efectivo recibido."
                    .into(),
            );
        }
        if self.received < self.cash {
            return Err("El efectivo recibido es menor que el efectivo aplicado.".into());
        }
        if self.cash == 0 && self.received != 0 {
            return Err(
                "Indica cuánto efectivo aplicar a la venta, o deja el recibido en cero.".into(),
            );
        }
        Ok(Balance {
            paid,
            remaining: total - paid,
            change: self.received - self.cash,
        })
    }

    pub fn confirm(&self, total: i64, has_products: bool) -> Result<Balance, String> {
        if !has_products {
            return Err("Agrega productos antes de cobrar.".into());
        }
        let balance = self.balance(total)?;
        if balance.remaining != 0 {
            return Err("Todavía queda saldo pendiente.".into());
        }
        Ok(balance)
    }
}
