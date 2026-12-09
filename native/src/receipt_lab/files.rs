use super::{LabResult, MAX_XML_BYTES};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn load_xml(path: &Path) -> LabResult<String> {
    let file = fs::File::open(path).map_err(|error| format!("No se pudo leer el XML: {error}"))?;
    let mut source = String::new();
    file.take((MAX_XML_BYTES + 1) as u64)
        .read_to_string(&mut source)
        .map_err(|error| format!("El XML debe ser texto UTF-8: {error}"))?;
    if source.len() > MAX_XML_BYTES {
        return Err("El XML supera 2 MiB.".into());
    }
    Ok(source)
}

pub fn save_pdf(path: &Path, bytes: &[u8]) -> LabResult<()> {
    if path
        .extension()
        .is_none_or(|extension| !extension.eq_ignore_ascii_case("pdf"))
        || !bytes.starts_with(b"%PDF-")
    {
        return Err("El destino debe terminar en .pdf y el documento debe estar generado.".into());
    }
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("No se pudo preparar la carpeta de destino: {error}"))?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                "El archivo ya existe. Elige otro nombre; no se sobrescribió.".into()
            } else {
                format!("No se pudo crear el PDF: {error}")
            }
        })?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(|error| format!("No se terminó de guardar el PDF; el archivo creado puede estar incompleto: {error}"))
}

pub fn temporary_pdf(bytes: &[u8]) -> LabResult<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "No se pudo obtener la hora local del sistema.")?
        .as_nanos();
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "almacen-boleta-prueba-{}-{stamp}-{sequence}.pdf",
        std::process::id()
    ));
    save_pdf(&path, bytes)?;
    Ok(path)
}

pub fn default_save_path() -> PathBuf {
    let root = directories::BaseDirs::new()
        .map(|dirs| dirs.data_local_dir().to_owned())
        .unwrap_or_else(std::env::temp_dir);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    root.join("cl.almacen.local")
        .join("boletas-prueba")
        .join(format!("boleta-prueba-{stamp}.pdf"))
}

fn spawn(mut command: Command) -> LabResult<()> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // Sin consola auxiliar; el visor sí es visible.
    }
    let mut child = command
        .spawn()
        .map_err(|error| format!("No se pudo abrir el visor local: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn open_pdf(path: &Path) -> LabResult<String> {
    if !path.is_file() {
        return Err("El PDF temporal ya no existe. Vuelve a generarlo.".into());
    }
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer.exe");
    #[cfg(target_os = "linux")]
    let mut command = Command::new("xdg-open");
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let mut command = Command::new("open");
    command.arg(path);
    spawn(command)?;
    Ok("Se solicitó abrir el PDF en el visor local predeterminado.".into())
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .map(|directory| directory.join(name))
        .find(|path| path.is_file())
}

pub fn print_dialog(path: &Path) -> LabResult<String> {
    if !path.is_file() {
        return Err("Genera un PDF antes de abrir impresión.".into());
    }
    #[cfg(target_os = "windows")]
    {
        let mut viewer = on_path("SumatraPDF.exe");
        if viewer.is_none() {
            viewer = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
                .iter()
                .filter_map(std::env::var_os)
                .map(|directory| PathBuf::from(directory).join("SumatraPDF/SumatraPDF.exe"))
                .find(|path| path.is_file());
        }
        if let Some(viewer) = viewer {
            let mut command = Command::new(viewer);
            command.arg("-print-dialog").arg(path);
            spawn(command)?;
            return Ok("Se solicitó el diálogo de impresión de SumatraPDF. Elige papel de 80 mm y tamaño real; no se imprime automáticamente.".into());
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(viewer) = on_path("okular") {
        let mut command = Command::new(viewer);
        command.arg("--print").arg(path);
        spawn(command)?;
        return Ok("Se solicitó el diálogo de impresión de Okular. Elige papel de 80 mm y tamaño real; no se imprime automáticamente.".into());
    }
    open_pdf(path)?;
    Ok("No se encontró un visor compatible con apertura directa del diálogo (SumatraPDF en Windows u Okular en Linux). Se solicitó abrir el visor predeterminado: usa Ctrl+P, papel de 80 mm y tamaño real.".into())
}
