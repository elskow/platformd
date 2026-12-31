use super::ensure_table;
use crate::runtime::branding::{BrandingConfig, RootMode};
use std::path::Path;
use toml_edit::{value, Table};

fn set_opt_str(table: &mut Table, key: &str, val: Option<&str>) {
    match val {
        Some(text) if !text.is_empty() => table[key] = value(text),
        _ => {
            table.remove(key);
        }
    }
}

fn set_opt_path(table: &mut Table, key: &str, val: Option<&Path>) {
    match val.and_then(Path::to_str) {
        Some(text) if !text.is_empty() => table[key] = value(text),
        _ => {
            table.remove(key);
        }
    }
}

pub(super) fn patch_branding(root: &mut Table, branding: &BrandingConfig) {
    let table = ensure_table(root, "branding");
    table["name"] = value(branding.name.as_str());
    let mode = match branding.root_mode {
        RootMode::Landing => "landing",
        RootMode::Login => "login",
        RootMode::Custom => "custom",
    };
    table["root_mode"] = value(mode);
    table["show_powered_by"] = value(branding.show_powered_by);
    set_opt_path(
        table,
        "custom_landing_path",
        branding.custom_landing_path.as_deref(),
    );
    set_opt_str(
        table,
        "custom_landing_url",
        branding.custom_landing_url.as_deref(),
    );
    set_opt_path(table, "logo_path", branding.logo_path.as_deref());
    set_opt_path(table, "favicon_path", branding.favicon_path.as_deref());
    set_opt_str(table, "accent_color", branding.accent_color.as_deref());
    set_opt_path(
        table,
        "custom_css_path",
        branding.custom_css_path.as_deref(),
    );
    set_opt_str(table, "support_url", branding.support_url.as_deref());
    set_opt_str(table, "footer_text", branding.footer_text.as_deref());
    set_opt_path(
        table,
        "error_pages_dir",
        branding.error_pages_dir.as_deref(),
    );
}
