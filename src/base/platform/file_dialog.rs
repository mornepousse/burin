//! The file dialogs: the computer's own, or the browser's picker and its downloads.

#[cfg(target_arch = "wasm32")]
use super::web;
use std::path::{Path, PathBuf};

/// The file dialogs, with the calls Burin makes. In a browser, saving gives a name to download to,
/// and opening shows the browser's picker: what's chosen arrives a moment later, through `picked`.
#[derive(Default)]
pub struct FileDialog {
    #[cfg(not(target_arch = "wasm32"))]
    inner: Option<rfd::FileDialog>,
    /// What kind of file it's about, from the first of its filters.
    #[cfg(not(target_arch = "wasm32"))]
    kind: Option<crate::base::platform::places::Kind>,
    /// The folder it opens in has been said.
    #[cfg(not(target_arch = "wasm32"))]
    placed: bool,
    #[cfg(target_arch = "wasm32")]
    extensions: Vec<String>,
    #[cfg(target_arch = "wasm32")]
    name: Option<String>,
}

impl FileDialog {
    pub fn new() -> Self {
        // Tests never open a window of the computer's: every pick answers "nothing chosen".
        #[cfg(all(not(target_arch = "wasm32"), test))]
        return FileDialog { inner: None, kind: None, placed: false };
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        return FileDialog { inner: Some(rfd::FileDialog::new()), kind: None, placed: false };
        #[cfg(target_arch = "wasm32")]
        return FileDialog::default();
    }

    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let first = extensions.first().map(|e| crate::base::platform::places::Kind::of(&e.to_string()));
            self.kind = self.kind.or(first);
            self.inner = self.inner.map(|d| d.add_filter(name, extensions));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = name.into();
            self.extensions.extend(extensions.iter().map(|e| e.to_string()));
        }
        self
    }

    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.inner = self.inner.map(|d| d.set_file_name(name));
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.name = Some(name.into());
        }
        self
    }

    #[allow(unused_mut)]
    pub fn set_directory(mut self, dir: impl AsRef<Path>) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.placed = true;
            self.inner = self.inner.map(|d| d.set_directory(dir));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = dir;
        self
    }

    /// The box, in the folder for its kind of file, and what keeps that folder once it's answered.
    #[cfg(not(target_arch = "wasm32"))]
    fn ready(self) -> Option<(rfd::FileDialog, impl Fn(&Path))> {
        let kind = self.kind;
        let folder = kind.filter(|_| !self.placed).and_then(crate::base::platform::places::opens_in);
        let inner = self.inner?;
        let inner = match folder {
            Some(f) => inner.set_directory(f),
            None => inner,
        };
        Some((inner, move |file: &Path| {
            if let Some(kind) = kind {
                crate::base::platform::places::went(kind, file);
            }
        }))
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (dialog, keep) = self.ready()?;
            dialog.pick_file().inspect(|f| keep(f))
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::pick(&self.extensions, false);
            None
        }
    }

    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (dialog, keep) = self.ready()?;
            dialog.pick_files().inspect(|f| f.iter().for_each(|f| keep(f)))
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::pick(&self.extensions, true);
            None
        }
    }

    /// A browser can't choose a folder for a program.
    pub fn pick_folder(self) -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        return self.inner?.pick_folder();
        #[cfg(target_arch = "wasm32")]
        None
    }

    pub fn save_file(self) -> Option<PathBuf> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (dialog, keep) = self.ready()?;
            dialog.save_file().inspect(|f| keep(f))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let ext = self.extensions.first().cloned().unwrap_or_else(|| "txt".into());
            let name = self.name.unwrap_or_else(|| format!("burin.{ext}"));
            Some(PathBuf::from(web::DOWNLOADS).join(name))
        }
    }
}
