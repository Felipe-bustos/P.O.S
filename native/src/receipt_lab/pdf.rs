//! PDF monocromático de 80 mm. Coma flotante solo para geometría, nunca dinero.
use super::{
    model::{money, quantity, Receipt},
    LabResult, WARNING,
};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

pub const WIDTH: f32 = 80.0 * 72.0 / 25.4;
pub const MARGIN: f32 = 10.0;
pub const MAX_HEIGHT: f32 = 3600.0; // Cortes solo entre productos en rollos muy extensos.
const FOOTER: f32 = 84.0;
const BODY_SIZE: f32 = 9.0;

#[derive(Clone, Debug)]
pub enum Draw {
    Text {
        text: String,
        x: f32,
        baseline: f32,
        size: f32,
        bold: bool,
    },
    Rule {
        top: f32,
    },
    Stamp {
        top: f32,
        height: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Page {
    pub height: f32,
    pub draws: Vec<Draw>,
}

struct Block {
    draws: Vec<Draw>,
    height: f32,
}

pub fn win_ansi(text: &str) -> LabResult<Vec<u8>> {
    text.chars()
        .map(|ch| {
            let code = ch as u32;
            if (32..=126).contains(&code) || (160..=255).contains(&code) {
                return Ok(code as u8);
            }
            let byte = match ch {
                '€' => 128,
                '‚' => 130,
                'ƒ' => 131,
                '„' => 132,
                '…' => 133,
                '†' => 134,
                '‡' => 135,
                'ˆ' => 136,
                '‰' => 137,
                'Š' => 138,
                '‹' => 139,
                'Œ' => 140,
                'Ž' => 142,
                '‘' => 145,
                '’' => 146,
                '“' => 147,
                '”' => 148,
                '•' => 149,
                '–' => 150,
                '—' => 151,
                '˜' => 152,
                '™' => 153,
                'š' => 154,
                '›' => 155,
                'œ' => 156,
                'ž' => 158,
                'Ÿ' => 159,
                _ => {
                    return Err(format!(
                        "El carácter {ch:?} no está soportado por la fuente térmica del prototipo."
                    ))
                }
            };
            Ok(byte)
        })
        .collect()
}

fn columns(size: f32) -> usize {
    ((WIDTH - 2.0 * MARGIN) / (size * 0.6)).floor() as usize
}

pub fn wrap(text: &str, count: usize) -> Vec<String> {
    let count = count.max(1);
    let mut result = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let mut remaining: Vec<char> = word.chars().collect();
        if !current.is_empty() && current.chars().count() + 1 + remaining.len() > count {
            result.push(std::mem::take(&mut current));
        }
        while remaining.len() > count {
            if !current.is_empty() {
                result.push(std::mem::take(&mut current));
            }
            result.push(remaining.drain(..count).collect());
        }
        if !remaining.is_empty() {
            if !current.is_empty() {
                current.push(' ');
            }
            current.extend(remaining);
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn text_block(text: &str, size: f32, bold: bool, centered: bool) -> LabResult<Block> {
    win_ansi(text)?;
    let lines = wrap(text, columns(size));
    let step = size + 3.0;
    let draws = lines
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let width = text.chars().count() as f32 * size * 0.6;
            Draw::Text {
                text: text.clone(),
                x: if centered {
                    (WIDTH - width) / 2.0
                } else {
                    MARGIN
                },
                baseline: index as f32 * step + size,
                size,
                bold,
            }
        })
        .collect();
    Ok(Block {
        draws,
        height: lines.len() as f32 * step,
    })
}

fn pair(label: &str, value: &str, size: f32, bold: bool) -> LabResult<Block> {
    let count = columns(size);
    let spaces = count
        .saturating_sub(label.chars().count() + value.chars().count())
        .max(1);
    let text = format!("{label}{}{value}", " ".repeat(spaces));
    // Conservar espacios de alineación; no pasar esta línea por el envoltorio de palabras.
    win_ansi(&text)?;
    if text.chars().count() > count {
        return Err("Monto demasiado ancho para el papel térmico.".into());
    }
    Ok(Block {
        draws: vec![Draw::Text {
            text,
            x: MARGIN,
            baseline: size,
            size,
            bold,
        }],
        height: size + 4.0,
    })
}

fn rule() -> Block {
    Block {
        draws: vec![Draw::Rule { top: 4.0 }],
        height: 10.0,
    }
}

fn append(page: &mut Page, cursor: &mut f32, block: Block) {
    for draw in block.draws {
        page.draws.push(match draw {
            Draw::Text {
                text,
                x,
                baseline,
                size,
                bold,
            } => Draw::Text {
                text,
                x,
                baseline: baseline + *cursor,
                size,
                bold,
            },
            Draw::Rule { top } => Draw::Rule { top: top + *cursor },
            Draw::Stamp { top, height } => Draw::Stamp {
                top: top + *cursor,
                height,
            },
        });
    }
    *cursor += block.height;
}

fn combine(blocks: Vec<Block>) -> Block {
    let mut page = Page {
        height: 0.0,
        draws: Vec::new(),
    };
    let mut height = 0.0;
    for block in blocks {
        append(&mut page, &mut height, block);
    }
    Block {
        draws: page.draws,
        height,
    }
}

fn start() -> LabResult<(Page, f32)> {
    let mut page = Page {
        height: 0.0,
        draws: Vec::new(),
    };
    let mut cursor = MARGIN;
    append(
        &mut page,
        &mut cursor,
        text_block(WARNING, 8.5, true, true)?,
    );
    append(&mut page, &mut cursor, rule());
    Ok((page, cursor))
}

pub fn layout(receipt: &Receipt) -> LabResult<Vec<Page>> {
    let totals = receipt.totals()?;
    let mut blocks = vec![
        text_block(&receipt.emitter.trade_name, 11.0, true, true)?,
        text_block(&receipt.emitter.legal_name, BODY_SIZE, false, true)?,
        text_block(
            &format!("RUT ficticio: {}", receipt.emitter.rut),
            BODY_SIZE,
            true,
            true,
        )?,
        text_block(&receipt.emitter.business, 8.0, false, true)?,
        text_block(&receipt.emitter.address, BODY_SIZE, false, true)?,
        text_block(&receipt.emitter.commune, BODY_SIZE, false, true)?,
        rule(),
        text_block("BOLETA ELECTRÓNICA - PRUEBA", 10.0, true, true)?,
        text_block(
            &format!("Tipo 39 / Folio ficticio {}", receipt.folio),
            BODY_SIZE,
            false,
            true,
        )?,
        text_block(&format!("Fecha: {}", receipt.date), BODY_SIZE, false, true)?,
        rule(),
    ];
    for item in &receipt.items {
        let mut detail = vec![
            text_block(&item.name, BODY_SIZE, true, false)?,
            text_block(
                &format!("{} x {}", quantity(item.quantity), money(item.price)),
                BODY_SIZE,
                false,
                false,
            )?,
        ];
        if item.discount > 0 {
            detail.push(pair(
                "Descuento línea",
                &money(item.discount),
                BODY_SIZE,
                false,
            )?);
        }
        detail.push(pair("Importe", &money(item.total()?), BODY_SIZE, false)?);
        detail.push(Block {
            draws: Vec::new(),
            height: 6.0,
        });
        blocks.push(combine(detail));
    }
    let mut totals_blocks = vec![
        rule(),
        pair("Subtotal bruto", &money(totals.subtotal), BODY_SIZE, false)?,
    ];
    if totals.line_discount > 0 {
        totals_blocks.push(pair(
            "Descuentos líneas",
            &money(totals.line_discount),
            BODY_SIZE,
            false,
        )?);
    }
    if receipt.general_discount > 0 {
        totals_blocks.push(pair(
            "Descuento general",
            &money(receipt.general_discount),
            BODY_SIZE,
            false,
        )?);
    }
    totals_blocks.extend([
        pair("Neto", &money(totals.net), BODY_SIZE, false)?,
        pair("IVA incluido (19%)", &money(totals.vat), BODY_SIZE, false)?,
        rule(),
        pair("TOTAL", &money(totals.total), 12.0, true)?,
        rule(),
    ]);
    blocks.push(combine(totals_blocks));
    blocks.push(Block {
        draws: vec![Draw::Stamp {
            top: 0.0,
            height: 64.0,
        }],
        height: 74.0,
    });
    blocks.push(text_block(
        "Sin resolución de autorización. No se puede verificar este ejemplo en SII.",
        8.0,
        false,
        true,
    )?);

    let (mut page, mut cursor) = start()?;
    let mut pages = Vec::new();
    for block in blocks {
        if cursor + block.height + FOOTER > MAX_HEIGHT {
            page.height = cursor + FOOTER;
            pages.push(page);
            (page, cursor) = start()?;
            append(
                &mut page,
                &mut cursor,
                text_block(
                    &format!("Continuación / Folio ficticio {}", receipt.folio),
                    8.5,
                    true,
                    true,
                )?,
            );
        }
        if cursor + block.height + FOOTER > MAX_HEIGHT {
            return Err("Un bloque excede la altura máxima del documento.".into());
        }
        append(&mut page, &mut cursor, block);
    }
    page.height = (cursor + FOOTER).max(200.0);
    pages.push(page);
    let count = pages.len();
    for (index, page) in pages.iter_mut().enumerate() {
        let mut cursor = page.height - FOOTER + 8.0;
        append(page, &mut cursor, rule());
        append(
            page,
            &mut cursor,
            text_block("No emitido ni enviado al SII.", 8.0, false, true)?,
        );
        append(
            page,
            &mut cursor,
            text_block("Sin CAF ni firma electrónica.", 8.0, false, true)?,
        );
        append(page, &mut cursor, text_block(WARNING, 8.0, true, true)?);
        append(
            page,
            &mut cursor,
            text_block(
                &format!("Página {} de {count}", index + 1),
                8.0,
                false,
                true,
            )?,
        );
    }
    Ok(pages)
}

pub fn generate(receipt: &Receipt) -> LabResult<Vec<u8>> {
    let pages = layout(receipt)?;
    let mut pdf = Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let regular = Ref::new(3);
    let bold = Ref::new(4);
    let info = Ref::new(5);
    pdf.catalog(catalog)
        .pages(tree)
        .pair(Name(b"Lang"), TextStr("es-CL"));
    pdf.document_info(info)
        .title(TextStr(WARNING))
        .creator(TextStr("Almacén Local - laboratorio PDF"));
    pdf.type1_font(regular)
        .base_font(Name(b"Courier"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(bold)
        .base_font(Name(b"Courier-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    let ids: Vec<_> = (0..pages.len())
        .map(|index| Ref::new(6 + index as i32 * 2))
        .collect();
    pdf.pages(tree)
        .kids(ids.iter().copied())
        .count(pages.len() as i32);
    for (page, id) in pages.iter().zip(ids) {
        let stream = Ref::new(id.get() + 1);
        let mut writer = pdf.page(id);
        writer
            .parent(tree)
            .media_box(Rect::new(0.0, 0.0, WIDTH, page.height))
            .contents(stream);
        writer
            .resources()
            .fonts()
            .pair(Name(b"R"), regular)
            .pair(Name(b"B"), bold);
        writer.finish();
        let mut content = Content::new();
        content.set_line_width(0.5);
        for draw in &page.draws {
            match draw {
                Draw::Text {
                    text,
                    x,
                    baseline,
                    size,
                    bold,
                } => {
                    content
                        .begin_text()
                        .set_font(Name(if *bold { b"B" } else { b"R" }), *size)
                        .next_line(*x, page.height - baseline)
                        .show(Str(&win_ansi(text)?))
                        .end_text();
                }
                Draw::Rule { top } => {
                    content
                        .move_to(MARGIN, page.height - top)
                        .line_to(WIDTH - MARGIN, page.height - top)
                        .stroke();
                }
                Draw::Stamp { top, height } => {
                    content
                        .rect(
                            MARGIN,
                            page.height - top - height,
                            WIDTH - MARGIN * 2.0,
                            *height,
                        )
                        .stroke();
                    for (index, text) in [
                        "ESPACIO RESERVADO PDF417",
                        "NO ES UN TIMBRE TRIBUTARIO",
                        "SIN CAF / SIN FIRMA",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let size = 8.0;
                        let x = (WIDTH - text.len() as f32 * size * 0.6) / 2.0;
                        content
                            .begin_text()
                            .set_font(Name(b"B"), size)
                            .next_line(x, page.height - top - 18.0 - index as f32 * 14.0)
                            .show(Str(text.as_bytes()))
                            .end_text();
                    }
                }
            }
        }
        pdf.stream(stream, &content.finish());
    }
    Ok(pdf.finish())
}

pub fn text_preview(receipt: &Receipt) -> LabResult<String> {
    let pages = layout(receipt)?;
    let mut lines = Vec::new();
    for (index, page) in pages.iter().enumerate() {
        if index > 0 {
            lines.push(format!("\n--- Página {} ---\n", index + 1));
        }
        for draw in &page.draws {
            match draw {
                Draw::Text { text, .. } => lines.push(text.clone()),
                Draw::Rule { .. } => lines.push("--------------------------------------".into()),
                Draw::Stamp { .. } => lines.push("[ESPACIO PDF417: SIN TIMBRE VÁLIDO]".into()),
            }
        }
    }
    // La vista de texto es informativa; el PDF completo no se recorta.
    if lines.len() > 350 {
        lines.truncate(350);
        lines.push("[Vista de texto resumida. Ver PDF para el contenido completo.]".into());
    }
    Ok(lines.join("\n"))
}
