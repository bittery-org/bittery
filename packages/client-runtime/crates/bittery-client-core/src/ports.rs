//! What Core asks of a host object. A native Runtime crosses threads, a Web Runtime never leaves its
//! Worker.

#[cfg(not(target_arch = "wasm32"))]
mod bounds {
    pub trait HostObject: Send {}
    impl<T: Send + ?Sized> HostObject for T {}
    pub trait HostPort: Send + Sync {}
    impl<T: Send + Sync + ?Sized> HostPort for T {}
}

#[cfg(target_arch = "wasm32")]
mod bounds {
    pub trait HostObject {}
    impl<T: ?Sized> HostObject for T {}
    pub trait HostPort {}
    impl<T: ?Sized> HostPort for T {}
}

pub use bounds::{HostObject, HostPort};
