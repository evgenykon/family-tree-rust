//! Ядро разбора формата `.at5` («Древо Жизни 5»).

pub mod edit;
pub mod fixture;
pub mod layout;
pub mod model;
pub mod parse;

pub use layout::build_layout;
pub use model::*;
pub use parse::{detect_format, load_tree, parse_at5, Error};
pub use edit::*;

/// Полный JSON дерева (dataset + layout).
pub fn load_tree_json(path: &std::path::Path) -> Result<String, Error> {
    let tree = load_tree(path)?;
    Ok(serde_json::to_string(&tree).unwrap_or_else(|e| format!("{{\"error\":\"{}\"}}", e)))
}
