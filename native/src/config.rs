//! Configuración previa a Slint y SQLite; no abre ni crea bases de datos.
use crate::error::AppError;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Environment {
    Development,
    Qa,
    Production,
}

impl Environment {
    fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "development" => Ok(Self::Development),
            "qa" => Ok(Self::Qa),
            "production" => Ok(Self::Production),
            _ => Err(invalid("APP_ENV debe ser development, qa o production.")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Qa => "qa",
            Self::Production => "production",
        }
    }

    fn filename(self) -> &'static str {
        match self {
            Self::Development => "almacen-local_dev.db",
            Self::Qa => "almacen-local_qa.db",
            Self::Production => "almacen-local.db",
        }
    }
}

pub struct AppConfig {
    pub environment: &'static str,
    pub database: PathBuf,
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::Validation(message.into())
}

fn variable(name: &str) -> Result<Option<String>, AppError> {
    std::env::var(name).map(Some).or_else(|error| match error {
        std::env::VarError::NotPresent => Ok(None),
        _ => Err(invalid(format!("{name} no contiene texto Unicode válido."))),
    })
}

impl AppConfig {
    pub fn load(args: impl IntoIterator<Item = String>) -> Result<Self, AppError> {
        let environment =
            Environment::parse(variable("APP_ENV")?.as_deref().unwrap_or("development"))?;
        let args: Vec<_> = args.into_iter().collect();
        let argument_path = match args.as_slice() {
            [] => None,
            [flag, path] if flag == "--database" && !path.is_empty() => Some(path.clone()),
            _ => return Err(AppError::Arguments),
        };
        let mut values = HashMap::new();
        // PROD solo recibe configuración explícita del proceso/instalación.
        if environment != Environment::Production {
            let directory = variable("APP_CONFIG_DIR")?
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
            if !directory.is_absolute() {
                return Err(invalid("APP_CONFIG_DIR debe ser una ruta absoluta."));
            }
            let filename = if environment == Environment::Qa {
                ".env.qa"
            } else {
                ".env.dev"
            };
            let file = directory.join(filename);
            let entries = dotenvy::from_path_iter(&file).map_err(|_| {
                invalid(format!(
                    "No se pudo leer {}. Configura el ambiente antes de iniciar.",
                    file.display()
                ))
            })?;
            for entry in entries {
                let (key, value) = entry
                    .map_err(|_| invalid(format!("Formato inválido en {}.", file.display())))?;
                if values.insert(key.clone(), value).is_some() {
                    return Err(invalid(format!(
                        "Variable duplicada en configuración: {key}."
                    )));
                }
            }
            if let Some(value) = values.get("APP_ENV") {
                if Environment::parse(value)? != environment {
                    return Err(invalid(
                        "APP_ENV del archivo no coincide con el ambiente seleccionado.",
                    ));
                }
            }
        }
        let path = argument_path
            .or(variable("DATABASE_PATH")?)
            .or_else(|| values.remove("DATABASE_PATH"))
            .ok_or_else(|| invalid("Falta DATABASE_PATH (ruta absoluta a una base existente)."))?;
        Self::resolve(environment, Path::new(&path))
    }

    fn resolve(environment: Environment, path: &Path) -> Result<Self, AppError> {
        if !path.is_absolute()
            || path.file_name().and_then(|name| name.to_str()) != Some(environment.filename())
        {
            return Err(invalid(format!(
                "{} requiere una ruta absoluta terminada en {}.",
                environment.name(),
                environment.filename()
            )));
        }
        let database = path.canonicalize().map_err(|_| {
            invalid(format!(
                "No existe o no es accesible la base configurada: {}.",
                path.display()
            ))
        })?;
        if !database.is_file()
            || database.file_name().and_then(|name| name.to_str()) != Some(environment.filename())
        {
            return Err(invalid(
                "La ruta resuelta no corresponde al archivo del ambiente seleccionado.",
            ));
        }
        Ok(Self {
            environment: environment.name(),
            database,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_or_empty_environment() {
        for value in ["", "prod", "QA", "development "] {
            assert!(Environment::parse(value).is_err());
        }
    }

    #[test]
    fn rejects_cross_environment_paths_before_accessing_files() {
        let root = std::env::temp_dir();
        for environment in [
            Environment::Development,
            Environment::Qa,
            Environment::Production,
        ] {
            for other in [
                Environment::Development,
                Environment::Qa,
                Environment::Production,
            ] {
                if environment != other {
                    assert!(AppConfig::resolve(environment, &root.join(other.filename())).is_err());
                }
            }
            assert!(AppConfig::resolve(environment, Path::new(environment.filename())).is_err());
        }
    }

    #[test]
    fn validates_existing_file_without_opening_sqlite() {
        let root = std::env::temp_dir().join(format!("almacen-config-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("almacen-local_qa.db");
        std::fs::write(&path, b"configuration test; not a database").unwrap();
        let config = AppConfig::resolve(Environment::Qa, &path).unwrap();
        assert_eq!(config.environment, "qa");
        assert_eq!(config.database, path.canonicalize().unwrap());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
