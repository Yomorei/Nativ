use std::{collections::HashMap, error::Error, ffi::c_void, path::Path};

use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};
use object::{Object, read::NameOrOrdinal};

use crate::pe;

mod audit;
pub use audit::{AuditEntry, Finding, audit_imports};

#[derive(Debug)]
pub struct ImportReport {
    pub checked: usize,
    pub system_resolved: usize,
    pub local_resolved: usize,
    pub unresolved: Vec<String>,
}

fn valid_library_name(name: &str) -> bool {
    name.ends_with(".dll")
        && !name.contains("..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn resolve(library: &Library, symbol: NameOrOrdinal<&[u8]>) -> Result<(), libloading::Error> {
    unsafe {
        match symbol {
            NameOrOrdinal::Name(name) => library.get::<*const c_void>(name).map(|_| ()),
            NameOrOrdinal::Ordinal(ordinal) => {
                library.get_ordinal::<*const c_void>(ordinal).map(|_| ())
            }
        }
    }
}

#[doc = "# Safety\nImported libraries and their initialization routines must be trusted."]
pub unsafe fn check_system_imports(data: &[u8]) -> Result<ImportReport, Box<dyn Error>> {
    unsafe { check_imports(data, None) }
}

#[doc = "# Safety\nApplication-local libraries, their dependencies and initialization routines must be trusted."]
pub unsafe fn check_application_imports(path: &Path) -> Result<ImportReport, Box<dyn Error>> {
    let path = path.canonicalize()?;
    let directory = path.parent().ok_or("Missing executable directory")?;
    let data = std::fs::read(&path)?;

    unsafe { check_imports(&data, Some(directory)) }
}

unsafe fn load_library(
    name: &str,
    directory: Option<&Path>,
) -> Result<(Library, bool), libloading::Error> {
    if let Some(directory) = directory {
        let path = directory.join(name);

        if path.is_file() {
            return unsafe {
                Library::load_with_flags(
                    path,
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
                )
            }
            .map(|library| (library, true));
        }
    }

    unsafe { Library::load_with_flags(name, LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map(|library| (library, false))
}

unsafe fn check_imports(
    data: &[u8],
    directory: Option<&Path>,
) -> Result<ImportReport, Box<dyn Error>> {
    let image = pe::parse(data)?;
    let mut libraries = HashMap::new();
    let mut name = String::new();

    let mut report = ImportReport {
        checked: 0,
        system_resolved: 0,
        local_resolved: 0,
        unresolved: Vec::new(),
    };

    for import in image.imports()? {
        let import = import?;

        name.clear();
        name.push_str(&String::from_utf8_lossy(import.library()));
        name.make_ascii_lowercase();

        report.checked += 1;

        let error = if !valid_library_name(&name) {
            "invalid library name".to_owned()
        } else {
            let library = match libraries.get(name.as_str()) {
                Some(library) => library,
                None => libraries
                    .entry(name.clone())
                    .or_insert_with_key(|name| unsafe { load_library(name.as_str(), directory) }),
            };

            match library {
                Ok((library, local)) => match resolve(library, import.name()) {
                    Ok(()) => {
                        if *local {
                            report.local_resolved += 1;
                        } else {
                            report.system_resolved += 1;
                        }

                        continue;
                    }
                    Err(error) => error.to_string(),
                },
                Err(error) => error.to_string(),
            }
        };

        report.unresolved.push(match import.name() {
            NameOrOrdinal::Name(symbol) => {
                format!("{name}!{}: {error}", String::from_utf8_lossy(symbol))
            }
            NameOrOrdinal::Ordinal(ordinal) => {
                format!("{name}!#{ordinal}: {error}")
            }
        });
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_names() {
        assert!(valid_library_name("kernel32.dll"));
        assert!(valid_library_name("api-ms-win-core-synch-l1-2-0.dll"));

        assert!(!valid_library_name("../kernel32.dll"));
        assert!(!valid_library_name(r"C:\Windows\kernel32.dll"));
        assert!(!valid_library_name(r"directory\kernel32.dll"));
        assert!(!valid_library_name("kernel32.exe"));
        assert!(!valid_library_name(""));
    }

    #[test]
    fn application_import_report() {
        let path = std::env::current_exe().unwrap();
        let report = unsafe { check_application_imports(&path) }.unwrap();

        assert!(report.checked > 0);
        assert!(report.system_resolved > 0);

        assert_eq!(
            report.checked,
            report.system_resolved + report.local_resolved + report.unresolved.len()
        );
    }

    #[test]
    fn system_symbol_resolution() {
        let library =
            unsafe { Library::load_with_flags("kernel32.dll", LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .unwrap();

        assert!(resolve(&library, NameOrOrdinal::Name(b"GetCurrentProcessId"),).is_ok());

        assert!(resolve(&library, NameOrOrdinal::Name(b"__nativ_nonexistent_export"),).is_err());
    }
}
