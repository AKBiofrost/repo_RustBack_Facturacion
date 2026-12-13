//! Generador de facturas electrónicas en PDF en memoria.
//!
//! #PASO-11-EMISION-FACTURA-Y-PDF
//! Usa `printpdf` en un documento A4 (210mm x 297mm) con coordenadas medidas desde la
//! esquina inferior izquierda (por eso `y` empieza arriba en `274.0` mm y va bajando).

use printpdf::{BuiltinFont, Color, Line, Mm, PdfDocument, PdfLayerReference, Point, Rgb};
use std::io::BufWriter;

use crate::{
    error::AppError,
    models::{InvoiceDetail, InvoiceStatus},
    tax::{format_cents, format_tax_rate},
};

/// Renderiza una factura completa (encabezado, cliente, ítems, impuestos y pie) a bytes `%PDF-...`.
pub fn generate_invoice_pdf(detail: &InvoiceDetail) -> Result<Vec<u8>, AppError> {
    let inv = &detail.invoice;
    let title = format!("Factura {}", inv.invoice_number);

    tracing::debug!(
        invoice_number = %inv.invoice_number,
        items = detail.items.len(),
        "[#PASO-11-EMISION-FACTURA-Y-PDF] Renderizando documento PDF A4"
    );

    let (doc, page1, layer1) = PdfDocument::new(&title, Mm(210.0), Mm(297.0), "Factura");
    let layer = doc.get_page(page1).get_layer(layer1);

    let font_regular = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| AppError::Internal(format!("Error cargando fuente PDF: {e}")))?;
    let font_bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| AppError::Internal(format!("Error cargando fuente bold PDF: {e}")))?;

    // Encabezado del emisor y datos fiscales de la factura
    layer.use_text("TIENDA TECH ONLINE S.A.", 18.0, Mm(20.0), Mm(274.0), &font_bold);
    layer.use_text(
        "RFC/ID Emisor: TTO-20260101-XYZ | ventas@tiendatech.local",
        9.5,
        Mm(20.0),
        Mm(267.0),
        &font_regular,
    );

    layer.use_text("FACTURA ELECTRONICA", 15.0, Mm(130.0), Mm(274.0), &font_bold);
    layer.use_text(
        format!("No: {}", inv.invoice_number),
        11.0,
        Mm(130.0),
        Mm(267.0),
        &font_bold,
    );
    layer.use_text(
        format!("Fecha: {}", inv.issued_at.format("%Y-%m-%d %H:%M UTC")),
        9.5,
        Mm(130.0),
        Mm(261.0),
        &font_regular,
    );

    let status_label = match inv.status {
        InvoiceStatus::Issued => "Estado: EMITIDA (PAGADA)",
        InvoiceStatus::Voided => "Estado: ANULADA (REEMBOLSADA)",
    };
    layer.use_text(status_label, 9.5, Mm(130.0), Mm(255.0), &font_bold);

    draw_horizontal_line(&layer, 20.0, 190.0, 249.0);

    // Bloque de datos del cliente y referencia de pago
    layer.use_text("DATOS DEL CLIENTE", 10.5, Mm(20.0), Mm(240.0), &font_bold);
    layer.use_text(
        format!("Cliente: {}", inv.customer_name),
        10.0,
        Mm(20.0),
        Mm(233.0),
        &font_regular,
    );
    layer.use_text(
        format!("Email: {}", inv.customer_email),
        10.0,
        Mm(20.0),
        Mm(227.0),
        &font_regular,
    );
    layer.use_text(
        format!("ID Fiscal (RFC/NIF): {}", inv.customer_tax_id),
        10.0,
        Mm(20.0),
        Mm(221.0),
        &font_regular,
    );
    layer.use_text(
        format!("Orden ID: {}", inv.order_id),
        9.0,
        Mm(120.0),
        Mm(233.0),
        &font_regular,
    );
    layer.use_text(
        format!("Ref. Pasarela: {}", inv.payment_reference),
        9.0,
        Mm(120.0),
        Mm(227.0),
        &font_regular,
    );

    draw_horizontal_line(&layer, 20.0, 190.0, 213.0);

    // Tabla de conceptos
    let mut y = 205.0_f32;
    layer.use_text("CONCEPTO", 9.5, Mm(20.0), Mm(y), &font_bold);
    layer.use_text("CANT.", 9.5, Mm(115.0), Mm(y), &font_bold);
    layer.use_text("P. UNIT", 9.5, Mm(135.0), Mm(y), &font_bold);
    layer.use_text("IMPORTE", 9.5, Mm(163.0), Mm(y), &font_bold);

    y -= 4.0;
    draw_horizontal_line(&layer, 20.0, 190.0, y);
    y -= 7.0;

    for item in &detail.items {
        if y < 55.0 {
            break;
        }
        let name = truncate_label(&item.product_name, 46);
        layer.use_text(name, 9.5, Mm(20.0), Mm(y), &font_regular);
        layer.use_text(item.quantity.to_string(), 9.5, Mm(118.0), Mm(y), &font_regular);
        layer.use_text(
            format_cents(item.unit_price_cents, &inv.currency),
            9.5,
            Mm(135.0),
            Mm(y),
            &font_regular,
        );
        layer.use_text(
            format_cents(item.line_total_cents, &inv.currency),
            9.5,
            Mm(163.0),
            Mm(y),
            &font_regular,
        );
        y -= 7.0;
    }

    y -= 4.0;
    draw_horizontal_line(&layer, 115.0, 190.0, y);
    y -= 8.0;

    // Resumen de subtotal, IVA y total
    layer.use_text("Subtotal:", 10.0, Mm(120.0), Mm(y), &font_regular);
    layer.use_text(
        format_cents(inv.subtotal_cents, &inv.currency),
        10.0,
        Mm(160.0),
        Mm(y),
        &font_regular,
    );

    y -= 7.0;
    layer.use_text(
        format!("IVA ({}):", format_tax_rate(inv.tax_rate_bps)),
        10.0,
        Mm(120.0),
        Mm(y),
        &font_regular,
    );
    layer.use_text(
        format_cents(inv.tax_cents, &inv.currency),
        10.0,
        Mm(160.0),
        Mm(y),
        &font_regular,
    );

    y -= 8.0;
    layer.use_text("TOTAL:", 12.0, Mm(120.0), Mm(y), &font_bold);
    layer.use_text(
        format_cents(inv.total_cents, &inv.currency),
        12.0,
        Mm(160.0),
        Mm(y),
        &font_bold,
    );

    // Pie de página
    draw_horizontal_line(&layer, 20.0, 190.0, 28.0);
    layer.use_text(
        "Documento generado automaticamente por el backend Rust (Axum + SQLx).",
        8.5,
        Mm(20.0),
        Mm(21.0),
        &font_regular,
    );

    let mut buffer = BufWriter::new(Vec::new());
    doc.save(&mut buffer)
        .map_err(|e| AppError::Internal(format!("Error al serializar PDF: {e}")))?;

    buffer
        .into_inner()
        .map_err(|e| AppError::Internal(format!("Error al extraer bytes del PDF: {e}")))
}

fn draw_horizontal_line(layer: &PdfLayerReference, x1: f32, x2: f32, y: f32) {
    layer.set_outline_color(Color::Rgb(Rgb::new(0.75, 0.78, 0.82, None)));
    layer.set_outline_thickness(0.8);
    let line = Line {
        points: vec![
            (Point::new(Mm(x1), Mm(y)), false),
            (Point::new(Mm(x2), Mm(y)), false),
        ],
        is_closed: false,
    };
    layer.add_line(line);
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let prefix: String = s.chars().take(max_chars.saturating_sub(3)).collect();
        format!("{prefix}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Invoice, OrderItem};
    use chrono::Utc;
    use uuid::Uuid;

    #[test]
    fn generates_valid_pdf_bytes() {
        let order_id = Uuid::new_v4();
        let detail = InvoiceDetail {
            invoice: Invoice {
                id: Uuid::new_v4(),
                invoice_number: "INV-2026-000001".to_string(),
                order_id,
                customer_name: "Ana Garcia".to_string(),
                customer_email: "ana@example.com".to_string(),
                customer_tax_id: "GAA900101XYZ".to_string(),
                subtotal_cents: 8999,
                tax_rate_bps: 1600,
                tax_cents: 1440,
                total_cents: 10439,
                currency: "USD".to_string(),
                status: InvoiceStatus::Issued,
                payment_reference: "pay_sim_12345".to_string(),
                issued_at: Utc::now(),
            },
            items: vec![OrderItem {
                id: Uuid::new_v4(),
                order_id,
                product_id: Uuid::new_v4(),
                product_name: "Teclado Mecanico Keychron K2".to_string(),
                unit_price_cents: 8999,
                quantity: 1,
                line_total_cents: 8999,
            }],
        };

        let pdf_bytes = generate_invoice_pdf(&detail).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert!(pdf_bytes.len() > 1000);
    }
}
