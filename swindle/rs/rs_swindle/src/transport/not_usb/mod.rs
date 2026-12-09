#[cfg(feature = "hosted")]
use crate::rpc::hosted::qt_runner as backend;
#[cfg(all(feature = "network", not(feature = "hosted")))]
use crate::transport::net as backend;

pub fn rngdb_output_flush() {
    backend::rngdb_output_flush()
}
pub fn rngdb_send_data(data: &str) {
    backend::rngdb_send_data(data.as_bytes())
}
pub fn rngdb_send_data_u8(data: &[u8]) {
    backend::rngdb_send_data(data)
}
