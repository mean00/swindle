//! Host transport backends (USB CDC, network, and hosted/non-USB stubs).

cfg_if::cfg_if! {
    if #[cfg(not(any(feature = "hosted", feature = "network")))] {
        pub(crate) mod usb;
    } else {
        pub(crate) mod not_usb;
    }
}

#[cfg(feature = "network")]
pub mod net;
