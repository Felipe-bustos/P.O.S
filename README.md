# Almacén Local

Aplicación de escritorio local desarrollada con Rust, Slint y SQLite.
El proyecto activo está en **native/** y su ejecución no necesita Node.js,
React, Tauri, WebView ni un servidor HTTP.

## Ejecutar

Desde la raíz del proyecto:

~~~powershell
cargo run --manifest-path native/Cargo.toml
~~~

### Ambientes DEV QA y PROD

`APP_ENV` selecciona `development` (predeterminado), `qa` o `production`.
DEV carga `native/.env.dev` y QA carga `native/.env.qa` mediante dotenvy.
Estos archivos son locales, ignorados por Git; usa `native/.env.example` como modelo.
Las configuraciones locales de este equipo apuntan a las bases existentes en
`C:/Users/Felipe Bustos/Desktop/POS/BD/Nueva carpeta/`.

~~~powershell
$env:APP_ENV="development"
cargo run --manifest-path native/Cargo.toml

$env:APP_ENV="qa"
cargo run --manifest-path native/Cargo.toml
~~~

En DEV/QA se busca el archivo en la carpeta `native/` del proyecto usado para
compilar, sin depender de la carpeta desde donde se inicia. Para mover el ejecutable,
define `APP_CONFIG_DIR` con la ruta absoluta de la carpeta de configuración.
El archivo es obligatorio y su `APP_ENV`, si existe, debe coincidir con el proceso.

`DATABASE_PATH` debe ser una ruta absoluta a un archivo existente. Prioridad:
`--database`, variable del proceso `DATABASE_PATH`, archivo del ambiente.
El nombre requerido es `almacen-local_dev.db` para DEV, `almacen-local_qa.db`
para QA y `almacen-local.db` para PROD. Se comprueba también la ruta resuelta
para rechazar enlaces a archivos con nombres de otro ambiente. Esto evita cruces
por nombres/rutas; no certifica el contenido ni detecta copias o enlaces duros.

PROD no carga ningún `.env`; la instalación o el proceso debe proporcionar su ruta:

~~~powershell
$env:APP_ENV="production"
$env:DATABASE_PATH="C:/ruta/produccion/almacen-local.db"
cargo run --manifest-path native/Cargo.toml -- --check-config
~~~

`--check-config` valida y muestra ambiente/ruta sin iniciar Slint ni abrir SQLite.
Quita esa opción para iniciar la aplicación. El título de la ventana muestra el
ambiente activo. Un ambiente desconocido, ruta ausente o configuración inválida
impide el inicio: no se recurre a otra base ni se crean archivos de datos.
No se configuran migraciones ni cambios de esquema.

Para compilar una versión optimizada:

~~~powershell
cargo build --release --manifest-path native/Cargo.toml
~~~

## Instalador de QA para Debian 13 AMD64

El workflow `.github/workflows/debian-qa.yml` empaqueta la aplicación activa de
`native/` (Rust + Slint + SQLite), no la aplicación heredada de `src-tauri/` y
React. No utiliza Node, WebKitGTK ni herramientas de Tauri. Slint está fijado en
1.18.1 y rusqlite usa SQLite integrado (`bundled`); las versiones resueltas se
leen de `native/Cargo.lock` y se muestran en el registro de compilación.

En GitHub, abre **Actions → Instalador Debian 13 AMD64 (QA) → Run workflow**.
El archivo del workflow debe estar disponible en la rama predeterminada para
habilitar su ejecución manual. No hay disparadores por push, despliegues ni
publicaciones de releases. Al terminar, descarga el artefacto
`almacen-local-debian13-amd64-qa`, que contiene únicamente un `.deb`.

Se compila dentro de `debian:13-slim` en un runner AMD64, con Rust estable,
`cargo build --release --locked` y caché vinculada a Rust y al manifiesto/lockfile.
El workflow registra la versión concreta de Rust; no fija una versión del
compilador porque el proyecto no declara una. Las bibliotecas enlazadas se
detectan con `dpkg-shlibdeps`; se añaden las dependencias que Winit carga
dinámicamente para X11 y Wayland, según su
[documentación](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_winit/).
La imagen Debian y Rust estable pueden actualizarse entre ejecuciones.

El paquete contiene solo el ejecutable optimizado, un acceso de escritorio para
QA y `/etc/almacen-local/.env.qa`, sin credenciales ni datos. Este último se marca
como archivo de configuración para conservar modificaciones locales durante
actualizaciones. No se incluyen código fuente, compiladores, cachés ni bases de
datos. No hay scripts de instalación que abran SQLite ni migren datos.

En la VM Debian 13 AMD64 con sesión gráfica, instala el archivo descargado:

~~~bash
sudo apt install ./almacen-local_<version>_amd64.deb
~~~

Antes de abrirlo, proporciona por separado una base de QA existente y compatible
llamada `almacen-local_qa.db`. Edita `/etc/almacen-local/.env.qa` para que
`DATABASE_PATH` sea su ruta absoluta real. El usuario de la aplicación debe tener
acceso de lectura/escritura al archivo y a su directorio; el instalador no
incluye ni crea esa base. No uses una base de producción para estas pruebas.

Puedes validar solo la configuración, sin abrir SQLite ni la ventana, con:

~~~bash
APP_ENV=qa APP_CONFIG_DIR=/etc/almacen-local almacen-local --check-config
~~~

Para iniciar, usa el acceso **Almacén Local (QA)** o el mismo comando sin
`--check-config`. La compilación del workflow y las pruebas funcionales en la
VM quedan pendientes de ejecución humana; la preparación del workflow no
certifica compatibilidad funcional ni modifica el estado de QA existente.

## Funciones disponibles

- Explorar categorías activas hasta tres niveles y filtrar sus descendientes.
- Buscar productos por nombre o ID, con una pausa de 350 ms al escribir.
- Consultar resultados en páginas de hasta 40 productos.
- Agregar productos y desactivarlos con confirmación.
- Seleccionar un producto y cambiar su categoría en un diálogo independiente.
- Dejar un producto sin categoría mediante confirmación adicional.
- Acceder a la ruta de SQLite, comprobación de apertura y atribución de Slint
  desde el menú **···**.

La flecha del árbol expande; el nombre aplica el filtro. Para reclasificar:
**Seleccionar → Cambiar categoría → Elegir destino → Guardar cambio**.
Navegar por el diálogo no modifica el filtro principal ni guarda cambios.

El módulo Ventas dispone de un frontend de demostración en memoria.
Todavía no se implementan ventas persistentes, caja, sincronización ni integración SII.
La interfaz no administra precios, stock ni imágenes. No se muestran datos comerciales simulados.

## Crear un producto con código de barras

En **Agregar producto**, escribe el nombre y, opcionalmente, escanea o ingresa
el código de barras antes de guardar. También está disponible en el diálogo
**Agregar producto manualmente**. El código conserva sus ceros iniciales.
Nombre y código se guardan en una sola transacción usando los mecanismos
existentes: si el código está duplicado (incluso en una presentación inactiva)
o falla su guardado, se revierte el alta completa y se conserva el formulario.
Sin código, se crea solamente el producto. Con código se agrega una presentación
con los valores predeterminados existentes, sin precio ni inventario nuevos.
El producto queda sin categoría para clasificarlo después.
## Edición de nombre y códigos de barras

En **Editar productos**, busca el producto, pulsa **Seleccionar** y luego
**Editar producto**. El formulario permite cambiar el nombre y el código
asociado a una presentación activa, o agregar una nueva presentación con código.
El código se conserva como texto, incluidos sus ceros iniciales, y debe ser único
incluso frente a presentaciones inactivas. Nombre y código se guardan juntos;
un fallo revierte ambos cambios.

La base debe contener **ProductoDetalle** con ID, Producto_ID, CodigoBarras,
Presentacion, PrecioVenta y Activo, según la estructura existente verificada.
No se crean ni modifican tablas. Las presentaciones nuevas usan los valores
predeterminados de la base: sin descripción y precio 0; no se crea inventario.
Las existentes conservan su precio e inventario. Vaciar el código lo quita
solo de la presentación elegida. El buscador de **Ventas** busca una coincidencia exacta
entre productos y presentaciones activos, mediante Enter o Buscar. Muestra
nombre, ID, categoría y presentación, con acceso al editor del producto.
La búsqueda usa una conexión de solo lectura; no interpreta el código como ID.

## Ventas y escaneo

**Ventas** es la pantalla inicial y reemplaza a Escanear código. Su buscador usa
la misma búsqueda exacta autorizada sobre el catálogo real. Con Enter, agrega
la presentación encontrada con su precio; los escaneos repetidos compatibles
acumulan cantidad. Sin un precio válido, informa el problema sin inventarlo.
La compra y el cobro siguen en memoria, sin registrar ventas ni inventario.

**Usar demo** permite probar el catálogo ficticio, la búsqueda por nombre,
productos por peso y pagos mixtos. No se mezcla con el catálogo real.
El [informe del módulo](native/src/sales/README.md) describe arquitectura,
archivos, reglas, atajos, validación y pendientes del backend. La paleta se
centraliza en `native/ui/sales/theme.slint`.

## Persistencia

La base debe existir y disponer de las tablas Categoria y Producto, incluida
la relación opcional Producto.Categoria_ID. La aplicación no crea bases vacías
ni ejecuta migraciones automáticamente.

La ruta se configura por ambiente según la sección de ejecución. El inicio ya no
utiliza automáticamente una base en APPDATA ni en el directorio de datos de Linux.

Las consultas están encapsuladas en repositorios y parametrizadas. La apertura
de diagnóstico solo comprueba la conexión en lectura; no certifica la integridad
ni la escritura. SQLite conserva sus reglas nativas de búsqueda LIKE/NOCASE,
sin normalización adicional de acentos.

## Estructura

~~~text
native/
  Cargo.toml         Dependencias y compilación
  Cargo.lock         Versiones reproducibles
  build.rs           Compilación de la interfaz Slint
  ui/                Interfaz y controles
  src/               Controlador, servicios, repositorios y conexión
  tests/             Pruebas con bases aisladas
~~~

Flujo: **Slint → controlador Rust → servicios → repositorios → SQLite**.
El acceso a disco se realiza fuera del hilo gráfico. Slint usa Winit y
renderizado por software; SQLite se compila con la opción bundled de rusqlite.

## Verificar

~~~powershell
cargo test --manifest-path native/Cargo.toml
cargo clippy --manifest-path native/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path native/Cargo.toml -- --check
~~~

Las 22 pruebas usan bases en memoria o rutas de prueba y no modifican la base real.
La interfaz se ha revisado en Windows a 1024 × 768 y 1366 × 768.
Queda pendiente validar Debian y medir memoria, arranque y rendimiento en el
hardware objetivo. El ejecutable compilado para Windows no es un binario Linux.

Documentación actualizada por Felipe Bustos el 2026-11-07.

## Marco de trabajo adoptado

Desde el 2026-11-07, el desarrollo se rige por la Constitución 2.0 y la Ley
General 01 v1.0, incorporadas por solicitud expresa de Felipe Bustos.
[AGENTS.md](AGENTS.md) identifica las normas, enlaza sus textos completos y
conserva la restricción humana sobre archivos SQL y consultas directas.
Esta incorporación es documental y no cambia la aplicación ni su base de datos.
#   P . O . S 
 
 