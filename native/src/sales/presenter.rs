//! Compra en memoria y búsqueda por el mecanismo autorizado de código de barras.
use super::{
    cart::{self, Cart, CartProduct, CatalogSource},
    catalog, parse_pesos,
    payments::Payment,
    pesos,
};
use crate::receipt_lab::{files as receipt_files, model::Receipt, pdf as receipt_pdf};
use crate::{AppWindow, SaleCatalogRow, SaleRow, SalesUi};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc, sync::mpsc, time::SystemTime};

struct Session {
    pending_scans: VecDeque<String>,
    cart: Cart,
    selected: i32,
    recent: i32,
    message: String,
    error: bool,
    completed: bool,
    completed_at: Option<SystemTime>,
    receipt_pdf: Option<PathBuf>,
    receipt_busy: bool,
    receipt_message: String,
    receipt_error: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            pending_scans: VecDeque::new(),
            cart: Cart::default(),
            selected: 0,
            recent: 0,
            message: "Escanea el código de barras del catálogo real y pulsa Enter.".into(),
            error: false,
            completed: false,
            completed_at: None,
            receipt_pdf: None,
            receipt_busy: false,
            receipt_message: String::new(),
            receipt_error: false,
        }
    }
}

impl Session {
    fn result(&mut self, result: Result<(), String>, success: &str) {
        self.error = result.is_err();
        self.message = result.err().unwrap_or_else(|| success.to_owned());
    }
    fn add(&mut self, window: &AppWindow, id: i32) {
        if self.completed || window.global::<SalesUi>().get_live_catalog() {
            return;
        }
        match self.cart.add(id) {
            Ok(line_id) => {
                self.selected = line_id;
                self.recent = line_id;
                self.error = false;
                self.message = "Producto agregado. Puedes continuar escaneando.".into();
                window.global::<SalesUi>().set_query("".into());
                focus_search(window);
            }
            Err(error) => self.result(Err(error), ""),
        }
    }
}

fn render(window: &AppWindow, session: &Session) {
    let ui = window.global::<SalesUi>();
    let rows: Vec<_> = session
        .cart
        .lines
        .iter()
        .map(|line| SaleRow {
            id: line.id,
            barcode: line.product.barcode.clone().into(),
            name: line.product.name.clone().into(),
            presentation: line.product.presentation.clone().into(),
            quantity: cart::quantity_text(line.quantity).into(),
            price: pesos(line.product.price).into(),
            discount: pesos(line.discount).into(),
            total: pesos(line.total()).into(),
        })
        .collect();
    if !ui.get_rows().iter().eq(rows.iter().cloned()) {
        ui.set_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    }
    let products = if ui.get_live_catalog() {
        Vec::new()
    } else {
        catalog::search(ui.get_query().as_str(), ui.get_category().as_str())
    };
    let rows: Vec<_> = products
        .into_iter()
        .map(|product| SaleCatalogRow {
            id: product.id,
            name: product.name.into(),
            presentation: product.presentation.into(),
            price: pesos(product.price).into(),
            barcode: product.barcode.into(),
        })
        .collect();
    if !ui.get_catalog().iter().eq(rows.iter().cloned()) {
        ui.set_catalog(ModelRc::from(Rc::new(VecModel::from(rows))));
    }
    ui.set_selected_id(session.selected);
    ui.set_recent_id(session.recent);
    ui.set_line_count(session.cart.lines.len() as i32);
    ui.set_subtotal(pesos(session.cart.subtotal()).into());
    ui.set_line_discounts(pesos(session.cart.line_discounts()).into());
    ui.set_total(pesos(session.cart.total()).into());
    ui.set_can_pay(
        !session.cart.lines.is_empty() && session.cart.total() > 0 && !session.completed,
    );
    ui.set_message(session.message.clone().into());
    ui.set_error(session.error);
    ui.set_completed(session.completed);
    ui.set_receipt_ready(session.receipt_pdf.is_some());
    ui.set_receipt_busy(session.receipt_busy);
    ui.set_receipt_status(session.receipt_message.clone().into());
    ui.set_receipt_error(session.receipt_error);
}

enum ReceiptAction {
    Generate,
    Save,
    Open,
    Print,
}

struct ReceiptResult {
    path: Option<PathBuf>,
    message: String,
}

fn start_receipt(
    window: &AppWindow,
    session: &mut Session,
    sender: &mpsc::Sender<Result<ReceiptResult, String>>,
    action: ReceiptAction,
) {
    if !session.completed || session.receipt_busy { return; }
    if matches!(&action, ReceiptAction::Generate) && session.receipt_pdf.is_some() { return; }
    let Some(issued) = session.completed_at else {
        session.receipt_error = true;
        session.receipt_message = "No se dispone de la fecha del cobro para generar el PDF.".into();
        return;
    };
    let cart = session.cart.clone();
    let source = session.receipt_pdf.clone();
    let destination = PathBuf::from(window.global::<SalesUi>().get_receipt_save_path().trim());
    let sender = sender.clone();
    let weak = window.as_weak();
    session.receipt_busy = true;
    session.receipt_error = false;
    session.receipt_message = "Procesando PDF de la venta confirmada...".into();
    let spawn = std::thread::Builder::new().name("pdf-venta-prueba".into()).spawn(move || {
        let result = (|| -> Result<ReceiptResult, String> {
            match action {
                ReceiptAction::Generate => {
                    let receipt = Receipt::from_sale(&cart, issued)?;
                    let bytes = receipt_pdf::generate(&receipt)?;
                    let path = receipt_files::temporary_pdf(&bytes)?;
                    Ok(ReceiptResult { path: Some(path), message: "PDF de esta venta generado. DOCUMENTO DE PRUEBA SIN VALIDEZ TRIBUTARIA.".into() })
                }
                ReceiptAction::Save => {
                    let source = source.ok_or("Genera el PDF antes de guardarlo.")?;
                    let bytes = std::fs::read(source).map_err(|error| format!("No se pudo leer el PDF generado: {error}"))?;
                    receipt_files::save_pdf(&destination, &bytes)?;
                    Ok(ReceiptResult { path: None, message: format!("PDF guardado en {}", destination.display()) })
                }
                ReceiptAction::Open => {
                    let source = source.ok_or("Genera el PDF antes de abrirlo.")?;
                    Ok(ReceiptResult { path: None, message: receipt_files::open_pdf(&source)? })
                }
                ReceiptAction::Print => {
                    let source = source.ok_or("Genera el PDF antes de imprimirlo.")?;
                    Ok(ReceiptResult { path: None, message: receipt_files::print_dialog(&source)? })
                }
            }
        })();
        if sender.send(result).is_ok() {
            let _ = weak.upgrade_in_event_loop(|window| window.global::<SalesUi>().invoke_receipt_result());
        }
    });
    if let Err(error) = spawn {
        session.receipt_busy = false;
        session.receipt_error = true;
        session.receipt_message = format!("El cobro se conserva, pero no se pudo iniciar la operación PDF: {error}");
    }
}

fn payment(window: &AppWindow, total: i64) -> Result<Payment, String> {
    let ui = window.global::<SalesUi>();
    match ui.get_payment_method() {
        0 => Payment::cash_tender(total, ui.get_received().as_str()),
        1 => Payment::card_tender(total, false),
        2 => Payment::card_tender(total, true),
        3 => Payment::parse(
            ui.get_cash().as_str(),
            ui.get_debit().as_str(),
            ui.get_credit().as_str(),
            ui.get_transfer().as_str(),
            ui.get_received().as_str(),
        ),
        _ => Err("Elige efectivo, tarjeta o pago mixto.".into()),
    }
}

fn render_payment(window: &AppWindow, session: &Session) {
    let ui = window.global::<SalesUi>();
    ui.set_can_confirm(false);
    match payment(window, session.cart.total()) {
        Ok(payment) => {
            let paid = payment.cash + payment.debit + payment.credit + payment.transfer;
            ui.set_paid(pesos(paid).into());
            ui.set_remaining(pesos((session.cart.total() - paid).max(0)).into());
            ui.set_change(pesos((payment.received - payment.cash).max(0)).into());
            match payment.balance(session.cart.total()) {
                Ok(balance) => {
                    ui.set_can_confirm(balance.remaining == 0 && !session.cart.lines.is_empty());
                    ui.set_payment_error(
                        if balance.remaining == 0 {
                            ""
                        } else {
                            if ui.get_payment_method() == 0 { "Escribe cuánto entrega el cliente. Debe cubrir el total para confirmar." } else { "Completa los montos aplicados para cubrir el saldo pendiente." }
                        }
                        .into(),
                    );
                }
                Err(error) => ui.set_payment_error(error.into()),
            }
        }
        Err(error) => {
            ui.set_paid("—".into());
            ui.set_remaining("—".into());
            ui.set_change("—".into());
            ui.set_payment_error(error.into());
        }
    }
}

fn focus_search(window: &AppWindow) {
    let ui = window.global::<SalesUi>();
    ui.set_focus_request(ui.get_focus_request().wrapping_add(1));
}

fn reset_payments(window: &AppWindow) {
    let ui = window.global::<SalesUi>();
    ui.set_payment_method(0);
    ui.set_cash("0".into());
    ui.set_debit("0".into());
    ui.set_credit("0".into());
    ui.set_transfer("0".into());
    ui.set_received("".into());
    ui.set_reference("".into());
    ui.set_payment_error("".into());
    ui.set_can_confirm(false);
}

#[derive(Clone)]
pub struct SalesPresenter {
    state: Rc<RefCell<Session>>,
}

impl SalesPresenter {
    // El controlador llama esto al liberar el trabajador, incluso tras operaciones de catálogo.
    pub fn process_pending_scan(&self, window: &AppWindow) {
        let ui = window.global::<SalesUi>();
        if window.get_busy() || !ui.get_live_catalog() {
            return;
        }
        let mut session = self.state.borrow_mut();
        if session.completed {
            return;
        }
        let Some(code) = session.pending_scans.pop_front() else {
            return;
        };
        ui.set_lookup_name("".into());
        ui.set_lookup_description("".into());
        session.error = false;
        session.message = "Buscando código en el catálogo real...".into();
        render(window, &session);
        window.set_barcode_text(code.into());
        window.invoke_lookup_barcode();
    }

    pub fn lookup_result(
        &self,
        window: &AppWindow,
        result: &Result<Option<crate::product_repository::BarcodeMatch>, crate::error::AppError>,
    ) {
        let ui = window.global::<SalesUi>();
        ui.set_lookup_busy(false);
        if !ui.get_live_catalog() {
            return;
        }
        let mut session = self.state.borrow_mut();
        match result {
            Ok(Some(found)) => {
                ui.set_lookup_name(found.product.name.clone().into());
                ui.set_lookup_description(
                    format!(
                        "{} · {} · {}",
                        found.detail.barcode,
                        if found.detail.presentation.is_empty() {
                            "Sin descripción"
                        } else {
                            &found.detail.presentation
                        },
                        pesos(found.unit_price),
                    )
                    .into(),
                );
                let product = CartProduct::from(found);
                match session.cart.add_product(product) {
                    Ok(id) => {
                        session.selected = id;
                        session.recent = id;
                        session.result(Ok(()), "Producto agregado con el precio del catálogo. Puedes seguir escaneando.");
                    }
                    Err(error) => session.result(Err(error), ""),
                }
            }
            Ok(None) => session.result(
                Err(
                    "No hay un producto y una presentación activos con ese código de barras."
                        .into(),
                ),
                "",
            ),
            Err(error) => session.result(Err(error.user_message()), ""),
        }
        render(window, &session);
        // No borrar ni seleccionar el campo: puede contener parte del siguiente escaneo.
    }
}

pub fn attach(window: &AppWindow) -> SalesPresenter {
    let state = Rc::new(RefCell::new(Session::default()));
    let (receipt_sender, receipt_receiver) = mpsc::channel::<Result<ReceiptResult, String>>();
    render(window, &state.borrow());
    // Todos estos eventos son de presentación; no se añaden comandos de backend.
    macro_rules! on {
        ($handler:ident, |$w:ident, $s:ident $(, $arg:ident)*| $body:block) => {{
            let weak = window.as_weak();
            let state = state.clone();
            window.global::<SalesUi>().$handler(move |$($arg),*| {
                if let Some($w) = weak.upgrade() {
                    let mut $s = state.borrow_mut();
                    $body
                    render(&$w, &$s);
                }
            });
        }};
    }
    on!(on_search_edited, |w, s| {
        if !s.completed {
            let ui = w.global::<SalesUi>();
            s.error = false;
            ui.set_lookup_name("".into());
            ui.set_lookup_description("".into());
            s.message = if ui.get_live_catalog() {
                "Pulsa Enter para buscar el código de barras en el catálogo real."
            } else {
                "Pulsa Enter para agregar un código demo o ver las coincidencias."
            }
            .into();
            if !ui.get_live_catalog() && ui.get_query().chars().any(char::is_alphabetic) {
                ui.set_frequent_open(true);
            }
        }
    });
    on!(on_search, |w, s| {
        if !s.completed {
            let ui = w.global::<SalesUi>();
            let query = ui.get_query().trim().to_owned();
            if query.is_empty() {
                s.result(Err("Escribe un código, nombre o presentación.".into()), "");
            } else if ui.get_live_catalog() {
                // Capturar y limpiar antes de consultar, también si el resultado será un error.
                ui.set_query("".into());
                focus_search(&w);
                if w.get_busy() {
                    s.pending_scans.push_back(query);
                    s.error = false;
                    s.message = "Código recibido. Se buscará al terminar la operación actual.".into();
                } else {
                    ui.set_lookup_name("".into());
                    ui.set_lookup_description("".into());
                    s.error = false;
                    s.message = "Buscando código en el catálogo real...".into();
                    w.set_barcode_text(query.into());
                    w.invoke_lookup_barcode();
                    if !ui.get_lookup_busy() && !w.get_busy() {
                        s.result(
                            Err(
                                "No se pudo iniciar la búsqueda. Vuelve a abrir la aplicación."
                                    .into(),
                            ),
                            "",
                        );
                    }
                }
            } else if let Some(product) = catalog::exact_barcode(&query) {
                ui.set_query("".into());
                focus_search(&w);
                s.add(&w, product.id);
            } else {
                let matches = catalog::search(&query, "");
                ui.set_category("".into());
                if matches.len() == 1 {
                    s.add(&w, matches[0].id);
                } else {
                    ui.set_frequent_open(true);
                    s.error = matches.is_empty();
                    s.message = if matches.is_empty() {
                        "No existe en el catálogo de demostración. Prueba 1001 o Arroz.".into()
                    } else {
                        format!(
                            "{} presentaciones encontradas. Elige Agregar en Productos rápidos.",
                            matches.len()
                        )
                    };
                }
            }
        }
    });
    on!(on_switch_catalog, |w, s| {
        let ui = w.global::<SalesUi>();
        if !s.cart.lines.is_empty() {
            s.result(
                Err(
                    "Inicia una nueva compra o cancela la actual antes de cambiar de catálogo."
                        .into(),
                ),
                "",
            );
        } else if !ui.get_lookup_busy() {
            ui.set_live_catalog(!ui.get_live_catalog());
            ui.set_query("".into());
            ui.set_category("".into());
            ui.set_lookup_name("".into());
            ui.set_lookup_description("".into());
            ui.set_frequent_open(!ui.get_live_catalog());
            s.error = false;
            s.message = if ui.get_live_catalog() {
                "Escanea un código del catálogo real y pulsa Enter."
            } else {
                "Catálogo de demostración: prueba 1001 o busca Arroz."
            }
            .into();
            focus_search(&w);
        }
    });
    on!(on_choose_category, |w, s, category| {
        w.global::<SalesUi>().set_category(category);
        s.error = false;
        s.message = "Elige un producto de demostración para agregarlo.".into();
    });
    on!(on_add_product, |w, s, id| {
        s.add(&w, id);
    });
    on!(on_select_line, |w, s, id| {
        if s.cart.line(id).is_ok() && !s.completed {
            s.selected = id;
            s.error = false;
            s.message = "Línea seleccionada. F4 cambia cantidad y descuento; Supr la quita.".into();
        }
    });
    on!(on_select_offset, |w, s, offset| {
        if !s.completed && !s.cart.lines.is_empty() {
            let index = s
                .cart
                .lines
                .iter()
                .position(|line| line.id == s.selected)
                .unwrap_or(0) as i32;
            let next = (index + offset).clamp(0, s.cart.lines.len() as i32 - 1);
            s.selected = s.cart.lines[next as usize].id;
        }
    });
    on!(on_change_quantity, |w, s, id, delta| {
        if !s.completed {
            let result = s.cart.change(id, delta);
            if result.is_ok() {
                s.selected = id;
            }
            s.result(result, "Cantidad actualizada.");
        }
    });
    on!(on_remove_selected, |w, s| {
        if !s.completed {
            let selected = s.selected;
            let result = s.cart.remove(selected);
            if result.is_ok() {
                s.selected = s.cart.lines.last().map(|line| line.id).unwrap_or(0);
                if s.cart.lines.is_empty() {
                    w.global::<SalesUi>().set_general_discount("0".into());
                }
            }
            s.result(result, "Línea quitada de la simulación.");
        }
    });
    on!(on_edit_quantity, |w, s, id| {
        if !s.completed {
            match s.cart.line(id) {
                Ok(line) => {
                    let ui = w.global::<SalesUi>();
                    ui.set_quantity_name(
                        format!("{} · {}", line.product.name, line.product.presentation).into(),
                    );
                    ui.set_quantity_text(cart::quantity_text(line.quantity).into());
                    ui.set_line_discount_text(line.discount.to_string().into());
                    ui.set_quantity_hint(
                        if line.product.fractional {
                            "Venta por kg: admite hasta tres decimales (ejemplo: 0,250)."
                        } else if line.product.source == CatalogSource::Real {
                            "Catálogo sin regla de fraccionamiento: usa cantidades enteras por ahora."
                        } else {
                            "Venta por unidad: solo cantidades enteras."
                        }
                        .into(),
                    );
                    ui.set_quantity_open(true);
                    s.selected = id;
                    s.error = false;
                }
                Err(error) => s.result(Err(error), ""),
            }
        }
    });
    on!(on_save_quantity, |w, s| {
        let ui = w.global::<SalesUi>();
        if ui.get_quantity_open() && !s.completed {
            let result = (|| {
                let quantity = cart::parse_quantity(ui.get_quantity_text().as_str())?;
                let discount = parse_pesos(ui.get_line_discount_text().as_str())?;
                let id = s.selected;
                s.cart.edit(id, quantity, discount)
            })();
            if result.is_ok() {
                ui.set_quantity_open(false);
                focus_search(&w);
            }
            s.result(result, "Cantidad y descuento actualizados.");
        }
    });
    on!(on_apply_discount, |w, s| {
        if !s.completed {
            let ui = w.global::<SalesUi>();
            let result = parse_pesos(ui.get_general_discount().as_str())
                .and_then(|discount| s.cart.discount(discount));
            s.result(result, "Descuento general aplicado.");
            ui.set_general_discount(s.cart.general_discount.to_string().into());
        }
    });
    on!(on_open_payment, |w, s| {
        if !s.completed {
            if s.cart.lines.is_empty() || s.cart.total() <= 0 {
                s.result(
                    Err("Agrega productos con un total mayor que cero antes de cobrar.".into()),
                    "",
                );
            } else {
                let ui = w.global::<SalesUi>();
                // No cobrar con un descuento escrito pero todavía no aplicado.
                match parse_pesos(ui.get_general_discount().as_str()) {
                    Ok(discount) if discount == s.cart.general_discount => {
                        s.error = false;
                        reset_payments(&w);
                        ui.set_payment_open(true);
                        render_payment(&w, &s);
                    }
                    _ => s.result(
                        Err("Aplica o corrige el descuento general antes de cobrar.".into()),
                        "",
                    ),
                }
            }
        }
    });
    on!(on_payment_edited, |w, s| {
        s.error = false;
        render_payment(&w, &s);
    });
    on!(on_choose_payment_method, |w, s, method| {
        let ui = w.global::<SalesUi>();
        if ui.get_payment_open() && !s.completed && (0..=3).contains(&method) {
            reset_payments(&w);
            ui.set_payment_method(method);
            s.error = false;
            render_payment(&w, &s);
        }
    });
    on!(on_exact_cash, |w, s| {
        let ui = w.global::<SalesUi>();
        if ui.get_payment_open() && !s.completed && ui.get_payment_method() == 0 {
            ui.set_received(s.cart.total().to_string().into());
            s.error = false;
            render_payment(&w, &s);
        }
    });
    let receipt_confirm_sender = receipt_sender.clone();
    on!(on_confirm_payment, |w, s| {
        let ui = w.global::<SalesUi>();
        if ui.get_payment_open() && !s.completed {
            match payment(&w, s.cart.total())
                .and_then(|payment| payment.confirm(s.cart.total(), !s.cart.lines.is_empty()))
            {
                Ok(balance) => {
                    s.completed = true;
                    s.completed_at = Some(SystemTime::now());
                    s.error = false;
                    let method = match ui.get_payment_method() {
                        0 => "Efectivo",
                        1 => "Tarjeta de débito",
                        2 => "Tarjeta de crédito",
                        _ => "Mixto / otros",
                    };
                    s.message = format!(
                        "Pago simulado · {} · Total {} · Vuelto {}. No se registró una venta real.",
                        method,
                        pesos(s.cart.total()),
                        pesos(balance.change)
                    );
                    ui.set_payment_open(false);
                    ui.set_can_confirm(false);
                    ui.set_receipt_save_path(receipt_files::default_save_path().display().to_string().into());
                    start_receipt(&w, &mut s, &receipt_confirm_sender, ReceiptAction::Generate);
                }
                Err(error) => {
                    ui.set_payment_error(error.into());
                    ui.set_can_confirm(false);
                }
            }
        }
    });
    let receipt_generate_sender = receipt_sender.clone();
    on!(on_generate_receipt, |w, s| {
        start_receipt(&w, &mut s, &receipt_generate_sender, ReceiptAction::Generate);
    });
    let receipt_save_sender = receipt_sender.clone();
    on!(on_save_receipt, |w, s| {
        start_receipt(&w, &mut s, &receipt_save_sender, ReceiptAction::Save);
    });
    let receipt_open_sender = receipt_sender.clone();
    on!(on_open_receipt, |w, s| {
        start_receipt(&w, &mut s, &receipt_open_sender, ReceiptAction::Open);
    });
    on!(on_print_receipt, |w, s| {
        start_receipt(&w, &mut s, &receipt_sender, ReceiptAction::Print);
    });
    on!(on_receipt_result, |w, s| {
        if let Ok(result) = receipt_receiver.try_recv() {
            s.receipt_busy = false;
            match result {
                Ok(result) => {
                    if let Some(path) = result.path { s.receipt_pdf = Some(path); }
                    s.receipt_error = false;
                    s.receipt_message = result.message;
                }
                Err(error) => {
                    s.receipt_error = true;
                    s.receipt_message = format!("El cobro se conserva. No se completó la operación PDF: {error}");
                }
            }
        }
    });
    on!(on_request_cancel, |w, s| {
        if !s.completed && !s.cart.lines.is_empty() {
            s.error = false;
            w.global::<SalesUi>().set_cancel_open(true);
        }
    });
    on!(on_confirm_cancel, |w, s| {
        let ui = w.global::<SalesUi>();
        if ui.get_cancel_open() && !s.completed {
            *s = Session::default();
            s.message = "Compra simulada cancelada. Puedes iniciar otra.".into();
            ui.set_cancel_open(false);
            ui.set_general_discount("0".into());
            ui.set_query("".into());
            reset_payments(&w);
            focus_search(&w);
        }
    });
    on!(on_new_sale, |w, s| {
        if s.completed && !s.receipt_busy {
            *s = Session::default();
            let ui = w.global::<SalesUi>();
            if !ui.get_live_catalog() {
                s.message = "Catálogo de demostración: prueba 1001 o busca Arroz.".into();
            }
            ui.set_completed(false);
            ui.set_general_discount("0".into());
            ui.set_query("".into());
            reset_payments(&w);
            focus_search(&w);
        }
    });
    on!(on_dismiss, |w, s| {
        let ui = w.global::<SalesUi>();
        ui.set_quantity_open(false);
        ui.set_payment_open(false);
        ui.set_cancel_open(false);
        s.error = false;
        s.message = "Acción cerrada. La compra se conserva.".into();
        focus_search(&w);
    });
    SalesPresenter { state }
}
