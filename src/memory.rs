use std::{ffi::c_void, ptr::NonNull, slice};

use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_DECOMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_NOACCESS, PAGE_READWRITE,
    VirtualAlloc, VirtualFree,
};
use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows::core::{Error, Result};

pub fn page_size() -> usize {
    let mut info = SYSTEM_INFO::default();

    unsafe {
        GetSystemInfo(&mut info);
    }

    info.dwPageSize as usize
}

pub struct Memory {
    base: NonNull<u8>,
    size: usize,
    page_size: usize,
}

impl Memory {
    pub fn reserve(size: usize) -> Result<Self> {
        let page_size = page_size();

        if size == 0 || size > isize::MAX as usize || !size.is_multiple_of(page_size) {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        let base = unsafe { VirtualAlloc(None, size, MEM_RESERVE, PAGE_NOACCESS) };

        let base = NonNull::new(base.cast::<u8>()).ok_or_else(Error::from_thread)?;

        Ok(Self {
            base,
            size,
            page_size,
        })
    }

    pub fn commit(&mut self, offset: usize, size: usize) -> Result<&mut [u8]> {
        let address = self.address(offset, size)?;

        let committed = unsafe { VirtualAlloc(Some(address), size, MEM_COMMIT, PAGE_READWRITE) };

        if committed.is_null() {
            return Err(Error::from_thread());
        }

        Ok(unsafe { slice::from_raw_parts_mut(committed.cast::<u8>(), size) })
    }

    pub fn decommit(&mut self, offset: usize, size: usize) -> Result<()> {
        let address = self.address(offset, size)?;

        unsafe { VirtualFree(address, size, MEM_DECOMMIT) }
    }

    pub(crate) fn release(self) -> std::result::Result<(), Self> {
        if unsafe { VirtualFree(self.base.as_ptr().cast(), 0, MEM_RELEASE) }.is_err() {
            return Err(self);
        }

        std::mem::forget(self);

        Ok(())
    }

    fn address(&self, offset: usize, size: usize) -> Result<*mut c_void> {
        if size == 0
            || !offset.is_multiple_of(self.page_size)
            || !size.is_multiple_of(self.page_size)
            || offset.checked_add(size).is_none_or(|end| end > self.size)
        {
            return Err(Error::from_hresult(E_INVALIDARG));
        }

        Ok(self.base.as_ptr().wrapping_add(offset).cast())
    }
}

unsafe impl Send for Memory {}

impl Drop for Memory {
    fn drop(&mut self) {
        let _ = unsafe { VirtualFree(self.base.as_ptr().cast(), 0, MEM_RELEASE) };
    }
}
