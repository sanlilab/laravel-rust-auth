use qrcode::QrCode;
use qrcode::render::svg;

use crate::error::TwoFactorError;

pub(crate) fn svg(contents: &str) -> laravel::Result<String> {
    let code = QrCode::new(contents.as_bytes()).map_err(|error| TwoFactorError::Setup(error.to_string()))?;

    Ok(code
        .render::<svg::Color<'_>>()
        .min_dimensions(192, 192)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}
