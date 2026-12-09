use std::{error::Error, mem::size_of};

use object::endian::LittleEndian as LE;

use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG};
use windows::Win32::System::{
    Diagnostics::Debug::FlushInstructionCache, Memory::*, Threading::GetCurrentProcess,
};

use super::{
    image::{populate_zeroed_image, validate_base},
    protection_plan,
};
use crate::memory::Memory;

pub struct ProtectedImage {
    _memory: Memory,
    base: *mut u8,
    size: usize,
}

impl ProtectedImage {
    pub fn new(data: &[u8], maximum_size: usize) -> Result<Self, Box<dyn Error>> {
        let image = super::parse(data)?;
        let size = image.nt_headers().optional_header.size_of_image.get(LE) as usize;

        if size > maximum_size {
            return Err("Image exceeds configured memory limit".into());
        }

        let plan = protection_plan(data)?;
        let mut memory = Memory::reserve(size)?;

        let bytes = memory.commit(0, size)?;
        let base = bytes.as_mut_ptr();

        let address = base.addr() as u64;

        validate_base(address, size)?;
        populate_zeroed_image(data, &image, address, bytes)?;

        for region in plan {
            let access = region.access;

            let protection = match (access.read, access.write, access.execute) {
                (_, true, true) => {
                    return Err("Writable executable region rejected".into());
                }
                (true, false, true) => PAGE_EXECUTE_READ,
                (false, false, true) => PAGE_EXECUTE,
                (_, true, false) => PAGE_READWRITE,
                (true, false, false) => PAGE_READONLY,
                (false, false, false) => PAGE_NOACCESS,
            };

            let mut previous = PAGE_PROTECTION_FLAGS::default();

            unsafe {
                VirtualProtect(
                    base.add(region.range.start).cast(),
                    region.range.len(),
                    protection,
                    &mut previous,
                )?;
            }
        }

        unsafe {
            FlushInstructionCache(GetCurrentProcess(), Some(base.cast()), size)?;
        }

        Ok(Self {
            _memory: memory,
            base,
            size,
        })
    }

    pub fn base(&self) -> u64 {
        self.base.addr() as u64
    }

    pub fn protection_at(&self, offset: usize) -> windows::core::Result<PAGE_PROTECTION_FLAGS> {
        if offset >= self.size {
            return Err(windows::core::Error::from_hresult(E_INVALIDARG));
        }

        let mut information = MEMORY_BASIC_INFORMATION::default();

        let returned = unsafe {
            VirtualQuery(
                Some(self.base.add(offset).cast()),
                &mut information,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };

        if returned == 0 {
            return Err(windows::core::Error::from_thread());
        }

        if information.State != MEM_COMMIT || information.AllocationBase != self.base.cast() {
            return Err(windows::core::Error::from_hresult(E_FAIL));
        }

        Ok(information.Protect)
    }
}

impl ProtectedImage {
    pub fn read_region(&self, offset: usize, length: usize) -> windows::core::Result<&[u8]> {
        let end = offset
            .checked_add(length)
            .filter(|&end| end <= self.size)
            .ok_or_else(|| windows::core::Error::from_hresult(E_INVALIDARG))?;

        if length == 0 {
            return Ok(&[]);
        }

        let page = crate::memory::page_size();
        let first = offset - offset % page;

        for address in (first..end).step_by(page) {
            match self.protection_at(address)? {
                PAGE_READONLY | PAGE_READWRITE | PAGE_EXECUTE_READ => {}
                _ => {
                    return Err(windows::core::Error::from_hresult(E_FAIL));
                }
            }
        }

        Ok(unsafe { std::slice::from_raw_parts(self.base.add(offset), length) })
    }
}
