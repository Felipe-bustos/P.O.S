// Ninguna prueba abre SQLite, consulta SII ni usa impresoras.
use super::{
    model::Receipt,
    pdf::{self, Draw},
    xml, EXAMPLE_XML,
};

fn example() -> Receipt {
    xml::parse(EXAMPLE_XML).unwrap()
}

fn recalculate(receipt: &mut Receipt) {
    for item in &mut receipt.items {
        item.declared_total = item.total().unwrap();
    }
    let total: u64 = receipt
        .items
        .iter()
        .map(|item| item.declared_total)
        .sum::<u64>()
        - receipt.general_discount;
    receipt.declared_total = total;
    receipt.declared_net = (total * 100 + 59) / 119;
    receipt.declared_vat = total - receipt.declared_net;
}

fn assert_inside(receipt: &Receipt) {
    for page in pdf::layout(receipt).unwrap() {
        assert!(page.height <= pdf::MAX_HEIGHT);
        for draw in page.draws {
            match draw {
                Draw::Text {
                    text,
                    x,
                    baseline,
                    size,
                    ..
                } => {
                    assert!(x >= pdf::MARGIN - 0.1);
                    assert!(
                        x + text.chars().count() as f32 * size * 0.6
                            <= pdf::WIDTH - pdf::MARGIN + 0.1,
                        "{text}"
                    );
                    assert!(baseline >= size && baseline + 3.0 < page.height, "{text}");
                }
                Draw::Rule { top } => assert!(top > 0.0 && top < page.height),
                Draw::Stamp { top, height } => assert!(top + height < page.height),
            }
        }
    }
}

#[test]
fn sample_xml_totals_and_tax_split_are_calculated_from_details() {
    let receipt = example();
    let totals = receipt.totals().unwrap();
    assert_eq!(receipt.items.len(), 3);
    assert_eq!(totals.subtotal, 6380);
    assert_eq!(totals.total, 6380);
    assert_eq!(totals.net, 5361);
    assert_eq!(totals.vat, 1019);
    assert_inside(&receipt);
    assert!(pdf::generate(&receipt).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn one_product_is_shorter_than_multiple_products() {
    let multiple = example();
    let mut single = multiple.clone();
    single.items.truncate(1);
    recalculate(&mut single);
    assert_eq!(single.totals().unwrap().total, 2600);
    assert!(pdf::layout(&single).unwrap()[0].height < pdf::layout(&multiple).unwrap()[0].height);
    assert_inside(&single);
}

#[test]
fn long_names_accents_enye_and_xml_entities_wrap_without_horizontal_clipping() {
    let long =
        "Ñandú &amp; café, piñón, azúcar, limón: presentación familiar muy extensa ".repeat(2);
    let source = EXAMPLE_XML.replace("Leche entera 1L", &long);
    let receipt = xml::parse(&source).unwrap();
    assert!(receipt.items[0].name.contains("Ñandú & café"));
    assert_eq!(
        pdf::win_ansi("ñáéíóúÑ").unwrap(),
        vec![241, 225, 233, 237, 243, 250, 209]
    );
    assert_inside(&receipt);
    assert!(pdf::layout(&receipt).unwrap()[0].height > pdf::layout(&example()).unwrap()[0].height);
}

#[test]
fn unbroken_words_and_literal_pdf_delimiters_are_safe() {
    let mut receipt = example();
    // Paréntesis sin cerrar: el serializador debe escaparlo para no romper el PDF.
    receipt.items[0].name = format!("{} (prueba \\ literal", "L".repeat(170));
    assert_inside(&receipt);
    let bytes = pdf::generate(&receipt).unwrap();
    assert!(bytes.windows(2).any(|window| window == b"\\("));
    assert!(pdf::wrap("largo", 0).len() >= 5);
}

#[test]
fn discounts_change_dynamic_totals_and_are_rendered() {
    let mut receipt = example();
    receipt.items[0].discount = 100;
    receipt.general_discount = 200;
    recalculate(&mut receipt);
    assert_eq!(receipt.totals().unwrap().total, 6080);
    let text = pdf::text_preview(&receipt).unwrap();
    assert!(text.contains("Descuento línea"));
    assert!(text.contains("Descuento general"));
    assert!(text.contains("$ 6.080"));
    assert_inside(&receipt);
}

#[test]
fn xml_amount_discounts_are_supported_and_validated() {
    let source = EXAMPLE_XML.replace("<MontoItem>2600</MontoItem>", "<DescuentoMonto>100</DescuentoMonto><MontoItem>2500</MontoItem>")
        .replace("</Documento>", "<DscRcgGlobal><NroLinDR>1</NroLinDR><TpoMov>D</TpoMov><TpoValor>$</TpoValor><ValorDR>200</ValorDR></DscRcgGlobal></Documento>")
        .replace("<MntNeto>5361</MntNeto>", "<MntNeto>5109</MntNeto>")
        .replace("<IVA>1019</IVA>", "<IVA>971</IVA>")
        .replace("<MntTotal>6380</MntTotal>", "<MntTotal>6080</MntTotal>");
    assert_eq!(xml::parse(&source).unwrap().totals().unwrap().total, 6080);
    assert!(
        xml::parse(&source.replace("<TpoValor>$</TpoValor>", "<TpoValor>%</TpoValor>")).is_err()
    );
}

#[test]
fn malformed_inconsistent_negative_duplicate_and_unsupported_xml_are_rejected() {
    for source in [
        "<DTE>".into(),
        EXAMPLE_XML.replace("6380", "6381"),
        EXAMPLE_XML.replace("<MontoItem>2600", "<MontoItem>2601"),
        EXAMPLE_XML.replace("<PrcItem>1300", "<PrcItem>-1300"),
        EXAMPLE_XML.replace("<PrcItem>1300", "<PrcItem>1300.5"),
        EXAMPLE_XML.replace(
            "<QtyItem>2</QtyItem>",
            "<QtyItem>2</QtyItem><QtyItem>2</QtyItem>",
        ),
        EXAMPLE_XML.replace("<TipoDTE>39", "<TipoDTE>41"),
        EXAMPLE_XML.replace("</Detalle>", "<IndExe>1</IndExe></Detalle>"),
        EXAMPLE_XML.replace("2026-12-08", "2026-02-30"),
    ] {
        assert!(
            xml::parse(&source).is_err(),
            "Se aceptó XML fuera del perfil"
        );
    }
}

#[test]
fn real_issuers_signatures_and_external_entities_are_rejected() {
    for source in [
        EXAMPLE_XML.replace("<RUTEmisor>0-0", "<RUTEmisor>12345678-9"),
        EXAMPLE_XML.replace("</Documento>", "<TED/></Documento>"),
        EXAMPLE_XML.replace("</Documento>", "<CAF/></Documento>"),
        EXAMPLE_XML.replace("</Documento>", "<Signature/></Documento>"),
        EXAMPLE_XML.replace(
            "<DTE version",
            "<!DOCTYPE DTE [<!ENTITY x SYSTEM 'file:///no-leer'>]><DTE version",
        ),
        EXAMPLE_XML.replace(super::WARNING, "BOLETA REAL"),
    ] {
        assert!(xml::parse(&source).is_err());
    }
}

#[test]
fn large_document_uses_dynamic_pages_without_splitting_or_clipping_items() {
    let mut receipt = example();
    let mut item = receipt.items[0].clone();
    item.quantity = 1000;
    receipt.items = (0..1000)
        .map(|index| {
            let mut row = item.clone();
            row.name = format!("Producto de prueba número {}", index + 1);
            row
        })
        .collect();
    recalculate(&mut receipt);
    let pages = pdf::layout(&receipt).unwrap();
    assert!(pages.len() > 1);
    assert_inside(&receipt);
    assert!(pdf::generate(&receipt).unwrap().len() < 2_000_000);
    receipt.items.push(item);
    recalculate(&mut receipt);
    assert!(receipt.totals().is_err());
}

#[test]
fn fractional_quantity_rounding_and_invalid_discounts_are_checked() {
    let mut receipt = example();
    receipt.items.truncate(1);
    receipt.items[0].quantity = 250;
    receipt.items[0].price = 1690;
    recalculate(&mut receipt);
    assert_eq!(receipt.totals().unwrap().total, 423);
    assert_inside(&receipt);
    receipt.items[0].discount = 424;
    assert!(receipt.totals().is_err());
}

#[test]
fn excessive_files_and_unsupported_glyphs_fail_without_silent_truncation() {
    assert!(xml::parse(&" ".repeat(super::MAX_XML_BYTES + 1)).is_err());
    let receipt = xml::parse(&EXAMPLE_XML.replace("Leche entera 1L", "Producto 🧾")).unwrap();
    assert!(pdf::generate(&receipt).is_err());
}
