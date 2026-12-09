use std::{
    collections::HashMap,
    error::Error,
    ffi::OsString,
    fs, io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};

use object::{
    Architecture, Object, ObjectKind,
    read::pe::PeFile64,
    read::{ExportFlags, ExportTarget, ImportFlags, NameOrOrdinal},
};

use windows::Win32::System::SystemInformation::GetSystemDirectoryW;

use super::valid_library_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    ExportFound,
    ForwardedExport,
    MissingExport,
    MissingCandidate,
    ApiSet,
    InvalidName,
    UnreadableCandidate,
}

#[derive(Debug)]
pub struct AuditEntry {
    pub library: String,
    pub symbol: String,
    pub delayed: bool,
    pub finding: Finding,
    pub candidate: Option<PathBuf>,
    pub error: Option<String>,
}

#[derive(Default)]
struct Exports {
    names: HashMap<Vec<u8>, Finding>,
    ordinals: HashMap<u16, Finding>,
}

impl Exports {
    fn get(&self, symbol: NameOrOrdinal<&[u8]>) -> Finding {
        match symbol {
            NameOrOrdinal::Name(name) => self.names.get(name),
            NameOrOrdinal::Ordinal(ordinal) => self.ordinals.get(&ordinal),
        }
        .copied()
        .unwrap_or(Finding::MissingExport)
    }
}

fn system_directory() -> io::Result<PathBuf> {
    let mut buffer = vec![0u16; 260];

    loop {
        let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;

        if length == 0 {
            return Err(io::Error::last_os_error());
        }

        if length < buffer.len() {
            buffer.truncate(length);

            return Ok(PathBuf::from(OsString::from_wide(&buffer)));
        }

        buffer.resize(length + 1, 0);
    }
}

fn read_exports(path: &Path) -> Result<Exports, Box<dyn Error>> {
    let data = fs::read(path)?;
    let image = PeFile64::parse(data.as_slice())?;

    if image.architecture() != Architecture::X86_64 || image.kind() != ObjectKind::Dynamic {
        return Err("Expected an x86-64 PE DLL".into());
    }

    let mut exports = Exports::default();

    for export in image.exports()? {
        let export = export?;

        let finding = match export.target() {
            ExportTarget::Address { .. } => Finding::ExportFound,
            ExportTarget::Reexport { .. } => Finding::ForwardedExport,
            _ => return Err("Unsupported PE export target".into()),
        };

        if let NameOrOrdinal::Name(name) = export.name() {
            exports.names.insert(name.to_vec(), finding);
        }

        if let ExportFlags::Pe { ordinal } = export.flags() {
            exports.ordinals.insert(ordinal.0, finding);
        }
    }

    Ok(exports)
}

fn find_candidate(name: &str, directory: &Path, system: &Path) -> io::Result<Option<PathBuf>> {
    for path in [directory.join(name), system.join(name)] {
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => return Ok(Some(path)),
            Ok(_) => {
                return Err(io::Error::other(format!(
                    "Not a regular file: {}",
                    path.display()
                )));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    Ok(None)
}

pub fn audit_imports(path: &Path) -> Result<Vec<AuditEntry>, Box<dyn Error>> {
    let path = path.canonicalize()?;
    let directory = path.parent().ok_or("Missing application directory")?;
    let system = system_directory()?;

    let data = fs::read(&path)?;
    let image = crate::pe::parse(&data)?;

    let mut cache = HashMap::new();
    let mut entries = Vec::new();

    for import in image.imports()? {
        let import = import?;
        let library = String::from_utf8_lossy(import.library()).to_ascii_lowercase();

        let symbol = match import.name() {
            NameOrOrdinal::Name(name) => String::from_utf8_lossy(name).into_owned(),
            NameOrOrdinal::Ordinal(ordinal) => format!("#{ordinal}"),
        };

        let delayed = matches!(import.flags(), ImportFlags::Pe { delay: true });

        let mut entry = AuditEntry {
            library,
            symbol,
            delayed,
            finding: Finding::MissingCandidate,
            candidate: None,
            error: None,
        };

        if !valid_library_name(&entry.library) {
            entry.finding = Finding::InvalidName;
        } else if entry.library.starts_with("api-ms-") || entry.library.starts_with("ext-ms-") {
            entry.finding = Finding::ApiSet;
        } else {
            let candidate = cache.entry(entry.library.clone()).or_insert_with(|| {
                find_candidate(&entry.library, directory, &system)
                    .map(|candidate| {
                        candidate.map(|path| {
                            let exports = read_exports(&path).map_err(|error| error.to_string());

                            (path, exports)
                        })
                    })
                    .map_err(|error| error.to_string())
            });

            match candidate {
                Ok(Some((path, exports))) => {
                    entry.candidate = Some(path.clone());

                    match exports {
                        Ok(exports) => {
                            entry.finding = exports.get(import.name());
                        }
                        Err(error) => {
                            entry.finding = Finding::UnreadableCandidate;
                            entry.error = Some(error.clone());
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    entry.finding = Finding::UnreadableCandidate;
                    entry.error = Some(error.clone());
                }
            }
        }

        entries.push(entry);
    }

    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_system_exports() {
        let path = system_directory().unwrap().join("kernel32.dll");
        let exports = read_exports(&path).unwrap();

        assert!(matches!(
            exports.get(NameOrOrdinal::Name(b"GetCurrentProcessId")),
            Finding::ExportFound | Finding::ForwardedExport
        ));

        assert_eq!(
            exports.get(NameOrOrdinal::Name(b"__nativ_nonexistent_export")),
            Finding::MissingExport
        );

        assert!(!exports.ordinals.is_empty());
    }

    #[test]
    fn audit_current_executable() {
        let path = std::env::current_exe().unwrap();
        let entries = audit_imports(&path).unwrap();

        assert!(!entries.is_empty());

        assert!(entries.iter().any(|entry| {
            entry.library == "kernel32.dll"
                && matches!(
                    entry.finding,
                    Finding::ExportFound | Finding::ForwardedExport
                )
        }));
    }
}
