//! Modelos, generación PDF y archivos reutilizados desde el flujo de ventas. Sin emisión SII.
pub mod files;
pub mod model;
pub mod pdf;
#[cfg(test)]
mod tests;
pub mod xml;

#[cfg(test)]
pub const EXAMPLE_XML: &str = include_str!("../../fixtures/boleta39-prueba.xml");
pub const WARNING: &str = "DOCUMENTO DE PRUEBA SIN VALIDEZ TRIBUTARIA";
pub const MAX_XML_BYTES: usize = 2 * 1024 * 1024;
pub type LabResult<T> = Result<T, String>;
