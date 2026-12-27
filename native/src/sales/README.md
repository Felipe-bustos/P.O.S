# Ventas: escaneo real y compra en memoria

## Integración de apertura, arqueo y cierre de caja solicitada el 2026-12-10

Estado: análisis del código completado; integración funcional pendiente de los
contratos persistentes. En este encargo no se ejecutaron consultas, pruebas,
compilaciones ni el aplicativo. No se modificaron código funcional ni esquema.

El encargo menciona React/Tauri y ventas e inventario persistentes. El código
activo sigue siendo Rust/Slint. `controller.rs` contiene comandos de catálogo y
diagnóstico; no hay comandos de caja o registro de ventas. En
`sales/presenter.rs`, `Session` representa la compra en memoria, no una
`CajaSesion`: confirmar el pago marca `completed`, guarda la hora y solicita
el PDF; no persiste venta, pagos ni inventario. No hay autenticación ni
repositorios de usuarios, cajas, sesiones, movimientos, arqueos o devoluciones.
No se deduce de ello que esas tablas falten en la base: no fue inspeccionada.

La lista de campos aportada no especifica tipos, nulabilidad, claves, valores
de estado, representación monetaria ni restricciones de unicidad. Se requieren
las definiciones existentes de Caja, CajaSesion, CajaMovimiento, CajaArqueo,
Venta, VentaDetalle, VentaPago y usuarios; también el contrato de inventario
que deba participar en la confirmación. Hace falta identificar qué estados
constituyen ventas válidas o anuladas, cómo se representan métodos de pago,
vuelto y devoluciones, y de dónde procede el usuario responsable. No se
asignarán IDs, estados ni conversiones monetarias arbitrarias.

La persistencia de ventas es una dependencia del cierre: agregar únicamente
una pantalla o una sesión en memoria no permite recuperar la caja al reiniciar,
recalcular desde pagos persistidos ni garantizar exclusión entre venta y cierre.
La apertura concurrente exige comprobar la garantía disponible en el esquema
y serializar la comprobación y escritura; si falta una garantía necesaria,
se documentará sin crear índices, tablas ni migraciones.

Una vez resueltos los contratos, la integración debe reutilizar la navegación
y controles Slint, el trabajador de `controller.rs`, las conexiones existentes
y la separación servicio/repositorio. Los cálculos serán Rust con importes
enteros según el contrato confirmado. `Payment.cash` representa efectivo
aplicado; `received` incluye el vuelto. Nunca se sumarán ambos ni se restará
el vuelto dos veces. No se crearán comandos Tauri en el código heredado.

Casos manuales pendientes para la implementación funcional:

- Apertura por caja/usuario reales, rechazo de segunda apertura y recuperación
  tras reiniciar; independencia entre dos cajas físicas.
- Venta sin sesión o con sesión cerrada rechazada; venta válida asociada a la
  sesión y confirmada junto con sus pagos e inventario, según contrato.
- Efectivo, tarjeta, transferencia y pagos mixtos; vuelto, anulaciones y
  devoluciones sin duplicar ingresos de ventas como movimientos.
- Ingresos/retiros positivos con motivo y usuario; rechazo sobre sesión cerrada.
- Arqueo cuadrado, faltante y sobrante; observación obligatoria con diferencias.
- Cierre duplicado, venta o movimiento concurrentes con cierre y bloqueo SQLite;
  fallo intermedio con reversión completa y conservación del historial.

Estos casos no han sido ejecutados. La implementación permanece pendiente;
este análisis no autoriza consultas directas ni operaciones de datos.

## Diagnóstico y decisión de arquitectura

La aplicación activa está en `native/`: Rust, Slint 1.18.1, Winit y renderizado
por software. El código React/Vite/Tauri de la raíz es heredado: `App.tsx`
solo monta `SetupPage`; el arranque Tauri instala plugins, pero no define
comandos de ventas ni un puente de ventas React–Rust. No se cambió ese código.
Se conserva Slint y no se agregan dependencias, servicios ni acceso a Internet.

Los repositorios nativos actuales sirven productos y categorías. La búsqueda exacta por barras ahora devuelve también PrecioVenta de la presentación,
mediante la misma consulta de lectura previamente autorizada. El contrato no
identifica unidades fraccionables ni reglas comerciales de descuentos.
La lectura de `sqlite_schema` realizada anteriormente en esta sesión mostró
Producto, ProductoDetalle, Categoria, Inventario y MovimientoInventario, sin
tablas Venta, VentaDetalle ni VentaPago. No se volvió a consultar la estructura:
la autorización SQL anterior cubría productos, no ventas. Esta observación
no certifica el estado actual de las tablas ni autoriza crearlas.

La pantalla principal es **Ventas**, que reemplaza a la vista separada Escanear
código. Su campo usa el mismo comando existente `LookupBarcode`, el mismo
trabajador y la conexión de solo lectura del catálogo real. No se añaden comandos
de almacenamiento. La coincidencia aporta nombre, código, presentación y precio
real; se agrega automáticamente si tiene un precio válido mayor que cero.
Si falta precio, muestra el resultado y un error sin asignar valores ficticios.
La identidad de la línea corresponde a ProductoDetalle.ID, no al producto padre.

Compra y cobro permanecen en memoria: no registran ventas, pagos ni inventario.
**Usar demo** cambia al catálogo ficticio anterior para probar precios, nombres
y productos por peso; solo se permite cambiar con la compra vacía. No se mezclan
fuentes en una compra. En catálogo real, este campo busca por código exacto;
la búsqueda por nombre sigue en Editar productos. En demo también busca nombres
y presentaciones. No existe búsqueda comercial real por nombre/presentación.
La compra se conserva al entrar a Editar o Agregar, pero se pierde al cerrar.

## Componentes y archivos

| Archivo | Responsabilidad |
| --- | --- |
| `catalog.rs` | Adaptador demo opcional, productos, precios y búsqueda local |
| `cart.rs` | Compra, líneas, cantidades, descuentos y totales informativos |
| `payments.rs` | Aplicación de pagos simulados, saldo, efectivo y vuelto |
| `presenter.rs` | Estado de sesión, modelos y callbacks de presentación Slint |
| `tests.rs` | Pruebas puras, sin archivos ni base de datos |
| `../../ui/sales/theme.slint` | Paleta, tipografía y tokens visuales |
| `../../ui/sales/controls.slint` | Botones, campos, etiquetas y superficie modal |
| `../../ui/sales/state.slint` | Contratos de filas, propiedades y eventos |
| `../../ui/sales/sales-view.slint` | Cabecera, búsqueda, tabla, rápidos, resumen y diálogos |

Se reutilizan la ventana, el menú, el ciclo de eventos y el patrón de modelos
Slint. Los controles de ventas se separan de los controles oscuros existentes
para respetar la nueva paleta sin cambiar Productos. Solo se añaden el acceso
Ventas al menú, la vista de ventas y el enlace inicial desde `controller.rs`.

## Uso

Escaneos consecutivos (cambio de código del 2026-12-10): al recibir Enter del
lector en Ventas, el código real se captura y el campo se limpia inmediatamente,
manteniendo el foco y la entrada habilitada durante la búsqueda. Los códigos
completos que llegan con el trabajador ocupado se conservan en una cola y se
consultan en orden cuando queda libre, incluidos códigos repetidos. La respuesta
anterior no borra ni selecciona el texto que ya se está escribiendo para el
siguiente escaneo. Esto también deja el campo preparado tras un código
inexistente o un producto sin precio válido. Se reutiliza la búsqueda existente;
no se añaden sentencias SQL. El lector debe enviar Enter al finalizar cada código.

Validación de este cambio: revisión estática del flujo y del diff; sin compilar,
ejecutar pruebas ni iniciar la aplicación. Pendiente comprobar manualmente dos
códigos distintos seguidos, un mismo código repetido (acumula cantidad), varios
escaneos rápidos mientras hay búsqueda activa, código inexistente seguido de
uno válido y un nuevo código parcialmente escrito al llegar el resultado previo.

Ejecutar desde la raíz y abrir **Ventas**, que es la vista inicial:

```powershell
cargo run --manifest-path native/Cargo.toml -- --database "C:/ruta/almacen-local.db"
```

Para el catálogo real, escanear un código ya guardado en la base.
Para ejemplos ficticios, elegir primero **Usar demo** y probar `1001` para Arroz, `1002` para Tallarines, `1005` para Plátanos por kg,
`1006` para Pan por kg y `001008` para Aceite. Esos códigos son ficticios y solo
funcionan en el modo demo. Buscar `Arroz` ofrece dos presentaciones; `500 g`
filtra por presentación. Un código exacto agrega directamente sin elegir
otra opción. Repetir un código acumula cantidad cuando no hay descuento de
línea que cambie sus condiciones. Tras agregar, el foco vuelve a búsqueda. El precio de la compra es una
instantánea informativa: el backend deberá revalidarlo al registrar una venta real.

En modo demo, Productos rápidos es ocultable y filtra por Despensa, Bebidas y Frescos;
no depende de imágenes. La tabla tiene desplazamiento propio cuando falta
ancho, conservando visibles el resumen y las acciones principales.

Atajos locales: F2 búsqueda, F4 cantidad/descuento, F12 cobro, Supr quitar la
línea seleccionada y flechas arriba/abajo seleccionar líneas. Supr y flechas
no manipulan la compra mientras se escribe en búsqueda o descuento general.
Escape solo cierra diálogos y conserva la compra. Tab recorre controles.
Cancelar una compra con líneas exige confirmación. Entrar a Editar o Agregar no
borra la compra. Tras confirmar el cobro, Nueva venta simulada la reinicia.

## Reglas explícitas de la simulación

Al pulsar **Cobrar**, se elige **Efectivo**, **Tarjeta** o **Mixto / otros**.
En efectivo basta escribir **¿Con cuánto paga?**: el importe aplicado se calcula
automáticamente hasta cubrir la compra y el exceso se muestra como vuelto.
**Paga el monto exacto** completa el recibido con el total. Si entrega menos,
queda saldo pendiente y la confirmación permanece deshabilitada.
En tarjeta se elige débito o crédito y se muestra el total que se aplica, con
vuelto cero; la referencia es opcional. Cambiar de método reinicia los importes
del diálogo, evitando que un vuelto anterior se arrastre a tarjeta.
Mixto / otros conserva la entrada separada de montos por método y efectivo
recibido. Todos estos cobros siguen siendo simulados.

- Moneda: pesos chilenos enteros. Entrada sin separadores ni signos.
- Catálogo real: cantidades enteras provisionales hasta disponer de una regla
  comercial de fraccionamiento verificada. No se deduce venta por peso del nombre.
- Cantidades demo: enteras por unidad; hasta tres decimales en los productos demo
  marcados por peso. Se admiten coma o punto decimal. Internamente son milésimas.
- Cada importe bruto de línea se redondea al peso más cercano, mitad hacia
  arriba, antes de restar descuentos. No se usa coma flotante monetaria.
- Descuentos: importes fijos en pesos, por línea y general. No pueden exceder
  el importe correspondiente. Las validaciones fallidas conservan la compra.
  Reducir una cantidad que deje un descuento general excesivo requiere corregir
  antes ese descuento. Quitar la última línea también reinicia ese descuento.
- Límite demo: 200 líneas, 999999 unidades por línea y $999.999.999 de subtotal.
- El cobro requiere líneas y total mayor que cero. Una compra totalmente
  descontada se puede editar o cancelar, pero no cobrar en esta primera versión.
- Efectivo, débito, crédito y transferencia son métodos provisionales simulados,
  no valores persistentes verificados contra un catálogo real.
- El efectivo aplicado es distinto del recibido. Vuelto = recibido − aplicado,
  sin contarlo como pago adicional. Los importes aplicados no exceden la venta.
- No se confirma sin cubrir el saldo, con efectivo recibido insuficiente ni
  con entradas inválidas. No hay transacciones bancarias ni comprobantes fiscales.

## Validación y límites

```powershell
cargo test --manifest-path native/Cargo.toml --lib sales::
cargo clippy --manifest-path native/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path native/Cargo.toml -- --check
```

Las pruebas nuevas verifican mezcla de pagos y vuelto, métodos individuales,
saldo pendiente, compra vacía, códigos inexistentes, ceros iniciales, búsqueda
por presentación, acumulación compatible, fracciones, redondeo, descuentos y
entradas fuera de límites. No ejecutan SQL ni pruebas de escritura existentes.

Resultado de la validación actual: 17 pruebas puras de ventas aprobadas;
Clippy con advertencias como errores, formato y revisión del diff correctos.
En la primera entrega se abrió la versión compilada y se verificó visualmente la vista inicial en
1120 × 730 de área de aplicación, con tabla, totales y acciones visibles.
La herramienta detectó interacción manual y bloqueó la entrada automatizada;
por eso no se completó la prueba interactiva de atajos, cancelación y cobro.
Falta verificar explícitamente 1024 × 768, 1366 × 768 y 1920 × 1080.

Actualización de integración: se comprobó visualmente que Ventas abre como
pantalla inicial, sin una vista separada de escaneo, y que Enter consulta el
catálogo real por el mecanismo existente. El código probado encontró su
producto con precio $0: mostró nombre, código, presentación y precio, y rechazó
agregarlo sin inventar un precio. El foco volvió al buscador con el código
seleccionado para reemplazarlo. No se guardaron datos reales. La incorporación
y acumulación con precio válido se verificaron mediante pruebas puras.

Queda pendiente el backend autorizado: contrato comercial real, identificación
de venta por peso, restricciones de descuentos y pagos, revalidación de precios,
confirmación transaccional y actualización de inventario. Las tablas reales
de ventas deberán verificarse con autorización específica antes de integrarlas.
No hay autenticación, gestión de caja, devoluciones, cierres ni integración SII.
La compilación Windows no verifica Linux ni un lector HID físico.
