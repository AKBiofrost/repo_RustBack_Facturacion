//! Cálculo financiero exacto de líneas, IVA y totales.
//!
//! #PASO-07-CALCULO-IMPUESTOS
//! #CONCEPTO-ARITMETICA-CENTAVOS
//! Nunca se usan flotantes (`f32`/`f64`) para dinero porque `0.1 + 0.2 != 0.3` en binario.
//! Todo se calcula en enteros:
//! - Dinero en centavos (`i64`): `$89.99` -> `8999`.
//! - Impuesto en puntos base (`i32`): `16.00%` -> `1600` (1% = 100 bps, 100% = 10_000 bps).

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub subtotal_cents: i64,
    pub tax_rate_bps: i32,
    pub tax_cents: i64,
    pub total_cents: i64,
}

/// Multiplica precio unitario por cantidad validando desbordamientos (`checked_mul`).
pub fn calculate_line_total(unit_price_cents: i64, quantity: i32) -> Result<i64, AppError> {
    if unit_price_cents < 0 {
        return Err(AppError::BadRequest(
            "El precio unitario no puede ser negativo".to_string(),
        ));
    }
    if quantity <= 0 {
        return Err(AppError::BadRequest(
            "La cantidad debe ser mayor a cero".to_string(),
        ));
    }

    unit_price_cents
        .checked_mul(i64::from(quantity))
        .ok_or_else(|| AppError::BadRequest("Desbordamiento al calcular linea de orden".to_string()))
}

/// Calcula el IVA con redondeo *half-up*: `(subtotal * bps + 5000) / 10_000`.
pub fn calculate_tax_cents(subtotal_cents: i64, tax_rate_bps: i32) -> Result<i64, AppError> {
    if subtotal_cents < 0 || tax_rate_bps < 0 {
        return Err(AppError::BadRequest(
            "Subtotal y tasa de impuesto deben ser no negativos".to_string(),
        ));
    }

    let numerator = subtotal_cents
        .checked_mul(i64::from(tax_rate_bps))
        .and_then(|v| v.checked_add(5_000))
        .ok_or_else(|| AppError::BadRequest("Desbordamiento al calcular IVA".to_string()))?;

    Ok(numerator / 10_000)
}

/// Suma todas las líneas, calcula el IVA y devuelve `Totals`.
pub fn calculate_totals(line_totals: &[i64], tax_rate_bps: i32) -> Result<Totals, AppError> {
    let mut subtotal_cents: i64 = 0;
    for &line in line_totals {
        subtotal_cents = subtotal_cents
            .checked_add(line)
            .ok_or_else(|| AppError::BadRequest("Desbordamiento en subtotal".to_string()))?;
    }

    let tax_cents = calculate_tax_cents(subtotal_cents, tax_rate_bps)?;
    let total_cents = subtotal_cents
        .checked_add(tax_cents)
        .ok_or_else(|| AppError::BadRequest("Desbordamiento en total".to_string()))?;

    tracing::debug!(
        subtotal_cents,
        tax_rate_bps,
        tax_cents,
        total_cents,
        "[#PASO-07-CALCULO-IMPUESTOS] Totales calculados en centavos"
    );

    Ok(Totals {
        subtotal_cents,
        tax_rate_bps,
        tax_cents,
        total_cents,
    })
}

pub fn format_cents(cents: i64, currency: &str) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    let major = abs / 100;
    let minor = abs % 100;
    format!("{sign}${major}.{minor:02} {currency}")
}

pub fn format_tax_rate(tax_rate_bps: i32) -> String {
    let whole = tax_rate_bps / 100;
    let frac = tax_rate_bps % 100;
    if frac == 0 {
        format!("{whole}%")
    } else {
        format!("{whole}.{frac:02}%")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_iva_and_total_with_half_up_rounding() {
        let line1 = calculate_line_total(8999, 1).unwrap();
        let line2 = calculate_line_total(3200, 2).unwrap();
        assert_eq!(line1, 8999);
        assert_eq!(line2, 6400);

        let totals = calculate_totals(&[line1, line2], 1600).unwrap();
        assert_eq!(totals.subtotal_cents, 15399);
        // 15399 * 1600 = 24_638_400 -> +5000 = 24_643_400 / 10_000 = 2464
        assert_eq!(totals.tax_cents, 2464);
        assert_eq!(totals.total_cents, 17863);
        assert_eq!(format_cents(totals.total_cents, "USD"), "$178.63 USD");
        assert_eq!(format_tax_rate(1600), "16%");
    }

    #[test]
    fn rejects_invalid_quantity() {
        assert!(calculate_line_total(1000, 0).is_err());
        assert!(calculate_line_total(1000, -1).is_err());
    }
}
