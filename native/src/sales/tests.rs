// Pruebas puras de presentación: no abren SQLite ni escriben archivos.
use super::{
    cart::{parse_quantity, quantity_text, Cart},
    catalog, parse_pesos,
    payments::Payment,
    pesos,
};

fn real_match(price: i64) -> crate::product_repository::BarcodeMatch {
    use crate::product_repository::{BarcodeMatch, Product, ProductDetail};
    BarcodeMatch {
        product: Product {
            id: 900,
            name: "Producto real de prueba".into(),
            category_id: None,
            category_name: None,
        },
        detail: ProductDetail {
            id: 42,
            barcode: "000042".into(),
            presentation: "Unidad".into(),
        },
        unit_price: price,
    }
}

#[test]
fn real_lookup_uses_presentation_identity_price_and_merges_repeated_scans() {
    use super::cart::{CartProduct, CatalogSource};
    let found = real_match(1790);
    let product = CartProduct::from(&found);
    assert_eq!(product.id, 42);
    assert_eq!(product.source, CatalogSource::Real);
    assert_eq!(product.barcode, "000042");
    assert_eq!(product.price, 1790);
    let mut cart = Cart::default();
    let first = cart.add_product(product.clone()).unwrap();
    assert_eq!(cart.add_product(product.clone()).unwrap(), first);
    assert_eq!(cart.lines.len(), 1);
    assert_eq!(cart.total(), 3580);
    let mut different = product;
    different.id = 43;
    assert_ne!(cart.add_product(different).unwrap(), first);
    assert_eq!(cart.lines.len(), 2);
}

#[test]
fn real_and_demo_products_cannot_mix_or_share_fake_prices() {
    use super::cart::CartProduct;
    let mut cart = Cart::default();
    for price in [0, -1, super::MAX_AMOUNT + 1] {
        assert!(cart
            .add_product(CartProduct::from(&real_match(price)))
            .is_err());
        assert!(cart.lines.is_empty());
    }
    cart.add_product(CartProduct::from(&real_match(1790)))
        .unwrap();
    let before = cart.clone();
    assert!(cart.add(1).is_err());
    assert_eq!(cart, before);
    let mut demo = Cart::default();
    demo.add(1).unwrap();
    assert!(demo
        .add_product(CartProduct::from(&real_match(1790)))
        .is_err());
}

#[test]
fn repeated_scan_merges_only_identical_commercial_conditions() {
    let mut cart = Cart::default();
    let first = cart.add(1).unwrap();
    assert_eq!(cart.add(1).unwrap(), first);
    assert_eq!(cart.lines.len(), 1);
    assert_eq!(cart.lines[0].quantity, 2000);
    assert_eq!(cart.total(), 2980);
    cart.edit(first, 2000, 200).unwrap();
    let second = cart.add(1).unwrap();
    assert_ne!(first, second);
    assert_eq!(cart.lines.len(), 2);
    assert_eq!(cart.total(), 4270);
    assert_eq!(cart.add(1).unwrap(), second);
}

#[test]
fn fractional_weights_round_half_up_and_unit_products_reject_fractions() {
    let mut cart = Cart::default();
    let weight = cart.add(5).unwrap();
    cart.edit(weight, parse_quantity("0,250").unwrap(), 0)
        .unwrap();
    assert_eq!(cart.total(), 423);
    assert_eq!(quantity_text(cart.lines[0].quantity), "0,25");
    let unit = cart.add(1).unwrap();
    let before = cart.clone();
    assert!(cart.edit(unit, 1500, 0).is_err());
    assert_eq!(cart, before);
}

#[test]
fn malformed_negative_zero_and_excessive_quantities_are_rejected() {
    for value in [
        "",
        "0",
        "0,000",
        "-1",
        "1e3",
        "NaN",
        ".5",
        "1.2.3",
        "1,2345",
        "9999999999999999999999",
        "1000000",
        "999999,001",
    ] {
        assert!(parse_quantity(value).is_err(), "{value}");
    }
    assert_eq!(parse_quantity(" 2 ").unwrap(), 2000);
    assert_eq!(parse_quantity("0.001").unwrap(), 1);
    assert_eq!(parse_quantity("999999").unwrap(), 999_999_000);
}

#[test]
fn discount_bounds_and_quantity_decrease_preserve_cart_on_error() {
    let mut cart = Cart::default();
    let id = cart.add(1).unwrap();
    let original = cart.clone();
    assert!(cart.edit(id, 1000, 1491).is_err());
    assert!(cart.edit(id, 1000, -1).is_err());
    assert!(cart.change(id, -1).is_err());
    assert!(cart.discount(1491).is_err());
    assert_eq!(cart, original);
    cart.add(1).unwrap();
    cart.discount(2000).unwrap();
    let before = cart.clone();
    assert!(cart.change(id, -1).is_err());
    assert_eq!(cart, before);
    cart.remove(id).unwrap();
    assert_eq!(cart.total(), 0);
    assert_eq!(cart.general_discount, 0);
}

#[test]
fn summary_separates_line_and_general_discounts() {
    let mut cart = Cart::default();
    let first = cart.add(1).unwrap();
    cart.add(2).unwrap();
    cart.edit(first, 1000, 100).unwrap();
    cart.discount(200).unwrap();
    assert_eq!(cart.subtotal(), 2480);
    assert_eq!(cart.line_discounts(), 100);
    assert_eq!(cart.total(), 2180);
}

#[test]
fn currency_uses_integer_pesos_and_rejects_invalid_or_overflowing_input() {
    assert_eq!(parse_pesos(" 15000 ").unwrap(), 15000);
    assert_eq!(parse_pesos("").unwrap(), 0);
    assert_eq!(pesos(15000), "$ 15.000");
    assert_eq!(pesos(0), "$ 0");
    for value in [
        "15.000",
        "15,50",
        "-1",
        "+1",
        "1e5",
        "1000000000",
        "999999999999999999999999",
    ] {
        assert!(parse_pesos(value).is_err(), "{value}");
    }
}

#[test]
fn cart_limit_and_missing_lines_fail_without_partial_changes() {
    let mut cart = Cart::default();
    let id = cart.add(8).unwrap();
    let before = cart.clone();
    assert!(cart.edit(id, 999_999_000, 0).is_err());
    assert!(cart.add(999).is_err());
    assert!(cart.remove(999).is_err());
    assert_eq!(cart, before);
}

#[test]
fn catalog_searches_names_presentations_accents_categories_and_exact_codes() {
    assert_eq!(catalog::search("Arroz", "").len(), 2);
    assert_eq!(catalog::search("500 g", "")[0].id, 7);
    assert_eq!(catalog::search("platanos", "")[0].id, 5);
    assert!(catalog::search("Arroz", "Bebidas").is_empty());
    assert_eq!(catalog::exact_barcode("001008").unwrap().id, 8);
    assert!(catalog::exact_barcode("1008").is_none());
    assert!(catalog::exact_barcode("1").is_none());
    assert!(catalog::search("código inexistente", "").is_empty());
}

#[test]
fn mixed_payment_separates_cash_received_applied_and_change() {
    let payment = Payment::parse("5000", "10000", "0", "0", "10000").unwrap();
    let result = payment.confirm(15000, true).unwrap();
    assert_eq!(result.paid, 15000);
    assert_eq!(result.remaining, 0);
    assert_eq!(result.change, 5000);
}

#[test]
fn each_single_payment_method_can_complete_a_simulation() {
    for payment in [
        Payment::parse("15000", "0", "0", "0", "20000").unwrap(),
        Payment::parse("0", "15000", "0", "0", "0").unwrap(),
        Payment::parse("0", "0", "15000", "0", "0").unwrap(),
        Payment::parse("0", "0", "0", "15000", "0").unwrap(),
    ] {
        assert_eq!(payment.confirm(15000, true).unwrap().paid, 15000);
    }
}

#[test]
fn simple_cash_tender_calculates_change_without_entering_applied_amount() {
    let exact = Payment::cash_tender(1490, "1490").unwrap();
    assert_eq!(exact.confirm(1490, true).unwrap().change, 0);
    let tender = Payment::cash_tender(1490, "5000").unwrap();
    assert_eq!(tender.cash, 1490);
    assert_eq!(tender.received, 5000);
    assert_eq!(tender.confirm(1490, true).unwrap().change, 3510);
    assert_eq!(tender.confirm(1490, true).unwrap().paid, 1490);
}

#[test]
fn simple_cash_rejects_incomplete_or_invalid_tender() {
    for amount in ["", "0", "1000"] {
        let payment = Payment::cash_tender(1490, amount).unwrap();
        assert!(payment.balance(1490).unwrap().remaining > 0);
        assert!(payment.confirm(1490, true).is_err());
        assert_eq!(payment.balance(1490).unwrap().change, 0);
    }
    for amount in ["-5000", "5.000", "1e4", "1000000000"] {
        assert!(Payment::cash_tender(1490, amount).is_err());
    }
    assert!(Payment::cash_tender(0, "5000").is_err());
}

#[test]
fn simple_debit_and_credit_apply_total_without_cash_or_change() {
    for credit in [false, true] {
        let payment = Payment::card_tender(1490, credit).unwrap();
        assert_eq!(payment.cash, 0);
        assert_eq!(payment.received, 0);
        assert_eq!(payment.debit, if credit { 0 } else { 1490 });
        assert_eq!(payment.credit, if credit { 1490 } else { 0 });
        assert_eq!(payment.confirm(1490, true).unwrap().change, 0);
    }
    assert!(Payment::card_tender(0, false).is_err());
    assert!(Payment::card_tender(super::MAX_AMOUNT + 1, true).is_err());
}

#[test]
fn empty_sale_pending_balance_and_zero_total_cannot_confirm() {
    let payment = Payment::parse("5000", "0", "0", "0", "5000").unwrap();
    assert_eq!(payment.balance(15000).unwrap().remaining, 10000);
    assert!(payment.confirm(15000, true).is_err());
    assert!(payment.confirm(5000, false).is_err());
    assert!(Payment::default().confirm(0, true).is_err());
}

#[test]
fn overapplication_insufficient_cash_and_unapplied_cash_are_rejected() {
    for payment in [
        Payment::parse("6000", "10000", "0", "0", "6000").unwrap(),
        Payment::parse("5000", "10000", "0", "0", "4000").unwrap(),
        Payment::parse("0", "15000", "0", "0", "5000").unwrap(),
    ] {
        assert!(payment.confirm(15000, true).is_err());
    }
    assert!(Payment::parse("-1", "0", "0", "0", "0").is_err());
}
