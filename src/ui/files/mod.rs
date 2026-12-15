//! Projects as files: new, open, save and import, printing, templates, and the copies kept in
//! case of trouble (earlier versions, work not yet saved).

pub(super) mod backups;
pub(super) mod carved_parts;
pub(super) mod drawing_import;
pub(super) mod exporting;
pub(super) mod file_actions;
pub(super) mod import_notice;
mod import_size;
pub(super) mod importing;
pub(super) mod printing;
pub(in crate::ui) mod project_io;
pub(in crate::ui) mod project_tabs;
pub(super) mod projtemplates;
pub(super) mod recovery;
pub(super) mod solidcraft_design;
