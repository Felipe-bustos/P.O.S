#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let check_only = args.iter().any(|arg| arg == "--check-config");
    args.retain(|arg| arg != "--check-config");
    let config = almacen_local::config::AppConfig::load(args)?;
    eprintln!(
        "Ambiente: {} | Base: {}",
        config.environment,
        config.database.display()
    );
    if check_only {
        return Ok(());
    }
    // Autor: Felipe Bustos | Fecha: 2026-10-31
    // El renderizador por software evita exigir una GPU moderna.
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    almacen_local::controller::run(config.database, config.environment)
}
