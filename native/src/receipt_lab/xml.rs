use super::{
    model::{Emitter, Item, Receipt, MAX_ITEMS, MAX_MONEY},
    LabResult, MAX_XML_BYTES, WARNING,
};
use roxmltree::{Document, Node, ParsingOptions};
const SII: &str = "http://www.sii.cl/SiiDte";
const DEMO: &str = "urn:almacen-local:pruebas";

fn children<'a, 'input>(
    parent: Node<'a, 'input>,
    namespace: &str,
    name: &str,
) -> Vec<Node<'a, 'input>> {
    parent
        .children()
        .filter(|node| node.has_tag_name((namespace, name)))
        .collect()
}
fn one<'a, 'input>(
    parent: Node<'a, 'input>,
    namespace: &str,
    name: &str,
) -> LabResult<Node<'a, 'input>> {
    let found = children(parent, namespace, name);
    if found.len() != 1 {
        return Err(format!("Se requiere exactamente un elemento {name}."));
    }
    Ok(found[0])
}
fn text(parent: Node<'_, '_>, namespace: &str, name: &str, max: usize) -> LabResult<String> {
    let node = one(parent, namespace, name)?;
    if node.children().any(|child| child.is_element()) {
        return Err(format!("{name} debe contener solo texto."));
    }
    let value = node.text().unwrap_or("").trim();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(format!(
            "Texto vacío, extenso o con caracteres de control en {name}."
        ));
    }
    Ok(value.into())
}
fn number(value: &str, label: &str) -> LabResult<u64> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!(
            "{label} debe ser un entero positivo en pesos, sin separadores."
        ));
    }
    value
        .parse::<u64>()
        .ok()
        .filter(|&value| value <= MAX_MONEY)
        .ok_or_else(|| format!("{label} fuera del límite experimental."))
}
fn amount(parent: Node<'_, '_>, name: &str) -> LabResult<u64> {
    number(&text(parent, SII, name, 18)?, name)
}
fn optional_amount(parent: Node<'_, '_>, name: &str) -> LabResult<u64> {
    if children(parent, SII, name).is_empty() {
        Ok(0)
    } else {
        amount(parent, name)
    }
}
fn allowed(parent: Node<'_, '_>, names: &[&str]) -> LabResult<()> {
    for node in parent.children().filter(Node::is_element) {
        if node.tag_name().namespace() != Some(SII) || !names.contains(&node.tag_name().name()) {
            return Err(format!(
                "El elemento {} no está soportado por este laboratorio.",
                node.tag_name().name()
            ));
        }
    }
    Ok(())
}
fn date(value: &str) -> LabResult<()> {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(index, ch)| index == 4 || index == 7 || ch.is_ascii_digit())
    {
        return Err("FchEmis debe tener formato AAAA-MM-DD.".into());
    }
    let year: u32 = value[..4].parse().map_err(|_| "Año inválido.")?;
    let month: usize = value[5..7].parse().map_err(|_| "Mes inválido.")?;
    let day: u32 = value[8..].parse().map_err(|_| "Día inválido.")?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(2002..=2050).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > days[month - 1]
    {
        return Err("FchEmis no es una fecha válida para el perfil experimental.".into());
    }
    Ok(())
}
fn quantity(value: &str) -> LabResult<u64> {
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or("");
    let decimal = parts.next().unwrap_or("");
    if parts.next().is_some() || decimal.len() > 3 || !decimal.bytes().all(|ch| ch.is_ascii_digit())
    {
        return Err("QtyItem admite hasta tres decimales con punto.".into());
    }
    let whole = number(whole, "QtyItem")?;
    let fraction: u64 = format!("{decimal:0<3}")
        .parse()
        .map_err(|_| "QtyItem inválido.")?;
    whole
        .checked_mul(1000)
        .and_then(|value| value.checked_add(fraction))
        .filter(|&value| value > 0 && value <= 999_999_000)
        .ok_or_else(|| "QtyItem fuera del rango experimental.".into())
}

pub fn parse(source: &str) -> LabResult<Receipt> {
    if source.len() > MAX_XML_BYTES {
        return Err("El XML supera 2 MiB.".into());
    }
    let document = Document::parse_with_options(
        source,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 100_000,
            ..Default::default()
        },
    )
    .map_err(|error| format!("XML inválido: {error}"))?;
    let root = document.root_element();
    if !root.has_tag_name((SII, "DTE")) || root.attribute("version") != Some("1.0") {
        return Err("Se esperaba DTE versión 1.0 en el espacio de nombres SII.".into());
    }
    if text(root, DEMO, "Prueba", 100)? != WARNING {
        return Err("Falta la advertencia experimental obligatoria.".into());
    }
    text(root, DEMO, "Timbre", 100)?;
    for node in root.descendants().filter(Node::is_element) {
        if ["Signature", "CAF", "TED"].contains(&node.tag_name().name()) {
            return Err("Solo se admite el marcador demo:Timbre, sin TED, CAF ni firma.".into());
        }
    }
    for node in root.children().filter(Node::is_element) {
        if !(node.has_tag_name((SII, "Documento"))
            || node.tag_name().namespace() == Some(DEMO)
                && ["Prueba", "NombreComercial", "Timbre"].contains(&node.tag_name().name()))
        {
            return Err("El DTE contiene campos fuera del perfil de prueba.".into());
        }
    }
    let body = one(root, SII, "Documento")?;
    allowed(body, &["Encabezado", "Detalle", "DscRcgGlobal"])?;
    let header = one(body, SII, "Encabezado")?;
    allowed(header, &["IdDoc", "Emisor", "Receptor", "Totales"])?;
    let id = one(header, SII, "IdDoc")?;
    allowed(id, &["TipoDTE", "Folio", "FchEmis", "IndServicio"])?;
    if amount(id, "TipoDTE")? != 39 || amount(id, "IndServicio")? != 3 {
        return Err("Solo se admite TipoDTE 39 e IndServicio 3 de prueba.".into());
    }
    let folio = amount(id, "Folio")?;
    if folio == 0 {
        return Err("El folio ficticio debe ser positivo.".into());
    }
    let issued = text(id, SII, "FchEmis", 10)?;
    date(&issued)?;
    let emitter = one(header, SII, "Emisor")?;
    allowed(
        emitter,
        &[
            "RUTEmisor",
            "RznSocEmisor",
            "GiroEmisor",
            "DirOrigen",
            "CmnaOrigen",
        ],
    )?;
    let rut = text(emitter, SII, "RUTEmisor", 10)?;
    if rut != "0-0" {
        return Err(
            "Este laboratorio solo admite RUTEmisor ficticio 0-0; no cargues emisores reales."
                .into(),
        );
    }
    let receiver = one(header, SII, "Receptor")?;
    allowed(receiver, &["RUTRecep"])?;
    if text(receiver, SII, "RUTRecep", 12)? != "66666666-6" {
        return Err("Solo se admite el receptor genérico del ejemplo.".into());
    }
    let lines = children(body, SII, "Detalle");
    if lines.is_empty() || lines.len() > MAX_ITEMS {
        return Err(format!("Se admiten de 1 a {MAX_ITEMS} detalles."));
    }
    let mut items = Vec::with_capacity(lines.len());
    for (index, line) in lines.into_iter().enumerate() {
        allowed(
            line,
            &[
                "NroLinDet",
                "NmbItem",
                "QtyItem",
                "PrcItem",
                "DescuentoMonto",
                "MontoItem",
            ],
        )?;
        if amount(line, "NroLinDet")? != (index + 1) as u64 {
            return Err("NroLinDet debe ser secuencial desde 1.".into());
        }
        items.push(Item {
            name: text(line, SII, "NmbItem", 200)?,
            quantity: quantity(&text(line, SII, "QtyItem", 16)?)?,
            price: amount(line, "PrcItem")?,
            discount: optional_amount(line, "DescuentoMonto")?,
            declared_total: amount(line, "MontoItem")?,
        });
    }
    let mut general_discount = 0u64;
    let discounts = children(body, SII, "DscRcgGlobal");
    if discounts.len() > 20 {
        return Err("Se admiten hasta 20 descuentos globales.".into());
    }
    for (index, discount) in discounts.into_iter().enumerate() {
        allowed(discount, &["NroLinDR", "TpoMov", "TpoValor", "ValorDR"])?;
        if amount(discount, "NroLinDR")? != (index + 1) as u64
            || text(discount, SII, "TpoMov", 1)? != "D"
            || text(discount, SII, "TpoValor", 1)? != "$"
        {
            return Err(
                "Solo se admiten descuentos globales D en pesos ($) con número secuencial.".into(),
            );
        }
        general_discount = general_discount
            .checked_add(amount(discount, "ValorDR")?)
            .filter(|&value| value <= MAX_MONEY)
            .ok_or("Descuento global excesivo.")?;
    }
    let totals = one(header, SII, "Totales")?;
    allowed(totals, &["MntNeto", "IVA", "MntTotal"])?;
    let result = Receipt {
        emitter: Emitter {
            trade_name: text(root, DEMO, "NombreComercial", 100)?,
            legal_name: text(emitter, SII, "RznSocEmisor", 100)?,
            rut,
            business: text(emitter, SII, "GiroEmisor", 80)?,
            address: text(emitter, SII, "DirOrigen", 70)?,
            commune: text(emitter, SII, "CmnaOrigen", 20)?,
        },
        folio,
        date: issued,
        items,
        general_discount,
        declared_net: amount(totals, "MntNeto")?,
        declared_vat: amount(totals, "IVA")?,
        declared_total: amount(totals, "MntTotal")?,
    };
    result.totals()?;
    Ok(result)
}
