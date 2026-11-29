use askama::Template;

pub struct PaletteRow {
    pub label: String,
    pub hint: &'static str,
    pub url: String,
}

#[derive(Template)]
#[template(path = "_palette_rows.html")]
pub struct PaletteRows {
    pub rows: Vec<PaletteRow>,
}
