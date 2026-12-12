# satellite-capi

This crate provides a C FFI wrapper for Satellite's native Rust API. 

The goal is to allow Satellite to be consumed by embedders in other languages and eventually also provide a stable ABI for Satellite by wrapping this crate again in a Rust API.

### Testing
The tests for the C API exposed by this crate live in the `satellite-capi-tests` crate that lives in `tests/capi`.
Refer to that crate's README.md for the rationale and how to run the tests.
