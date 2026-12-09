use nativ::memory::{Memory, page_size};
use windows::core::Result;

#[test]
fn memory_commit() -> Result<()> {
    let page = page_size();
    let mut memory = Memory::reserve(page * 4)?;

    let bytes = memory.commit(page, page * 2)?;

    assert!(bytes.iter().all(|&byte| byte == 0));

    bytes.fill(0xAB);

    let bytes = memory.commit(page, page * 2)?;

    assert!(bytes.iter().all(|&byte| byte == 0xAB));

    Ok(())
}

#[test]
fn memory_decommit() -> Result<()> {
    let page = page_size();
    let mut memory = Memory::reserve(page * 2)?;

    memory.commit(0, page)?.fill(0xFF);
    memory.commit(page, page)?.fill(0xAB);

    memory.decommit(0, page)?;

    let bytes = memory.commit(0, page)?;

    assert!(bytes.iter().all(|&byte| byte == 0));

    let adjacent = memory.commit(page, page)?;

    assert!(adjacent.iter().all(|&byte| byte == 0xAB));

    Ok(())
}

#[test]
fn reject_invalid_reservation() {
    assert!(Memory::reserve(0).is_err());
    assert!(Memory::reserve(page_size() + 1).is_err());
    assert!(Memory::reserve(usize::MAX).is_err());
}

#[test]
fn reject_invalid_ranges() -> Result<()> {
    let page = page_size();
    let mut memory = Memory::reserve(page * 2)?;

    assert!(memory.commit(0, 0).is_err());
    assert!(memory.commit(1, page).is_err());
    assert!(memory.commit(0, page + 1).is_err());
    assert!(memory.commit(page, page * 2).is_err());
    assert!(memory.commit(usize::MAX, page).is_err());

    assert!(memory.decommit(0, 0).is_err());
    assert!(memory.decommit(1, page).is_err());
    assert!(memory.decommit(page * 2, page).is_err());

    Ok(())
}
