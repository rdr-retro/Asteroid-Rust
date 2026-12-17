//! PNG decoding lives in android2-vm (BitmapFactory needs it too);
//! re-exported here for drawable loading.
pub use android2_vm::png::{decode_png, PngImage};
