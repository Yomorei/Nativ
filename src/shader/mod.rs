mod decode;
mod translate;

pub use decode::{Instruction, Operand, decode};
pub use translate::translate;
