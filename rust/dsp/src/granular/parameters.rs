//! Single physical parameter schema, also consumed by the native host and WebView.
use std::ffi::c_char;

pub const COUNT: usize = 25;
#[repr(C)]
pub struct Descriptor {
    pub id: *const c_char,
    pub name: *const c_char,
    pub unit: *const c_char,
    pub minimum: f32,
    pub maximum: f32,
    pub initial: f32,
    pub skew: f32,
}
// Only constructed below with pointers to immutable, static C strings.
unsafe impl Sync for Descriptor {}

macro_rules! p {
    ($id:literal,$name:literal,$unit:literal,$min:expr,$max:expr,$initial:expr,$skew:expr) => {
        Descriptor {
            id: concat!($id, "\0").as_ptr().cast(),
            name: concat!($name, "\0").as_ptr().cast(),
            unit: concat!($unit, "\0").as_ptr().cast(),
            minimum: $min,
            maximum: $max,
            initial: $initial,
            skew: $skew,
        }
    };
}

pub static PARAMETERS: [Descriptor; COUNT] = include!(concat!(env!("OUT_DIR"), "/parameters.rs"));
pub fn defaults() -> [f32; COUNT] {
    std::array::from_fn(|i| PARAMETERS[i].initial)
}
