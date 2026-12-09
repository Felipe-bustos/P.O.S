//! Generador experimental reproducible, sin iniciar la aplicación ni acceder a SQLite.
use almacen_local::receipt_lab::{files, model::money, pdf, xml};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err(
            "Uso: boleta_pdf XML_DE_PRUEBA PDF_DESTINO (el destino no debe existir)".into(),
        );
    }
    let receipt = xml::parse(&files::load_xml(&PathBuf::from(&args[0]))?)?;
    let bytes = pdf::generate(&receipt)?;
    files::save_pdf(&PathBuf::from(&args[1]), &bytes)?;
    println!(
        "PDF experimental generado: {} | {} productos | Total {} | {} páginas",
        PathBuf::from(&args[1]).display(),
        receipt.items.len(),
        money(receipt.totals()?.total),
        pdf::layout(&receipt)?.len()
    );
    Ok(())
}
