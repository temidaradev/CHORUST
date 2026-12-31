//! Safe Rust wrapper over `libchrorust_gpu`.

use std::ffi::CStr;
use std::os::raw::{c_char, c_int};

pub const CR_OK: c_int = 0;
pub const CR_ERR_BAD_ARGS: c_int = 1;
pub const CR_ERR_NO_DEVICE: c_int = 2;
pub const CR_ERR_SYCL: c_int = 3;

pub const N_IMMS: usize = 5;
pub const N_SHIFTS: usize = 9;
pub const MAX_VECS: usize = 64;
pub const MAX_LEN: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImmConfig {
    pub imm: [i64; N_IMMS],
    pub shift: [u32; N_SHIFTS],
}

impl Default for ImmConfig {
    fn default() -> Self {
        Self {
            imm: [1, -1, 2, 3, 63],
            shift: [1, 2, 3, 4, 8, 16, 31, 32, 63],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SearchParams {
    pub len: u32,
    pub arity: u32,
    pub n_vecs: u32,
    pub max_hits: u32,
    pub imms: ImmConfig,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SearchStats {
    pub n_hits: u64,
    pub tested: u64,
    pub total_ms: f64,
    pub kernel_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Gpu,
    Cpu { threads: u32 },
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub hits: Vec<u64>,
    pub stats: SearchStats,
}

unsafe extern "C" {
    fn chrorust_gpu_init(name: *mut c_char, name_len: usize) -> c_int;
    fn chrorust_last_error() -> *const c_char;
    fn chrorust_search_gpu(
        params: *const SearchParams,
        xs: *const u64,
        ys: *const u64,
        want: *const u64,
        hits: *mut u64,
        stats: *mut SearchStats,
    ) -> c_int;
    fn chrorust_search_cpu(
        params: *const SearchParams,
        xs: *const u64,
        ys: *const u64,
        want: *const u64,
        hits: *mut u64,
        stats: *mut SearchStats,
        threads: u32,
    ) -> c_int;
    fn chrorust_run(cand: u64, len: u32, imms: *const ImmConfig, x: u64, y: u64) -> u64;
    fn chrorust_filter_batch(
        cand: u64,
        len: u32,
        imms: *const ImmConfig,
        xs: *const u64,
        ys: *const u64,
        want: *const u64,
        n_vecs: u64,
        first_fail_idx: *mut u64,
    ) -> u64;
    fn chrorust_format(cand: u64, len: u32, imms: *const ImmConfig, buf: *mut c_char, buf_len: usize);
}

fn last_error_str() -> String {
    unsafe {
        let p = chrorust_last_error();
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

pub fn gpu_init() -> Result<String, String> {
    let mut buf = [0u8; 256];
    let rc = unsafe { chrorust_gpu_init(buf.as_mut_ptr() as *mut c_char, buf.len()) };
    if rc != CR_OK {
        return Err(format!("chrorust_gpu_init failed (rc={rc}): {}", last_error_str()));
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Ok(String::from_utf8_lossy(&buf[..end]).into_owned())
}

pub fn search(
    device: Device,
    len: u32,
    arity: u32,
    imms: ImmConfig,
    xs: &[u64],
    ys: &[u64],
    want: &[u64],
    max_hits: u32,
) -> Result<SearchResult, String> {
    if xs.len() != ys.len() || xs.len() != want.len() || xs.is_empty() || xs.len() > MAX_VECS {
        return Err(format!("invalid vector length {}", xs.len()));
    }
    let params = SearchParams {
        len,
        arity,
        n_vecs: xs.len() as u32,
        max_hits,
        imms,
    };
    let mut hits = vec![0u64; max_hits as usize];
    let mut stats = SearchStats::default();
    let rc = unsafe {
        match device {
            Device::Gpu => chrorust_search_gpu(
                &params,
                xs.as_ptr(),
                ys.as_ptr(),
                want.as_ptr(),
                hits.as_mut_ptr(),
                &mut stats,
            ),
            Device::Cpu { threads } => chrorust_search_cpu(
                &params,
                xs.as_ptr(),
                ys.as_ptr(),
                want.as_ptr(),
                hits.as_mut_ptr(),
                &mut stats,
                threads,
            ),
        }
    };
    if rc != CR_OK {
        return Err(format!("search failed (rc={rc}): {}", last_error_str()));
    }
    let stored = (stats.n_hits as usize).min(max_hits as usize);
    hits.truncate(stored);
    Ok(SearchResult { hits, stats })
}

pub fn run(cand: u64, len: u32, imms: &ImmConfig, x: u64, y: u64) -> u64 {
    unsafe { chrorust_run(cand, len, imms, x, y) }
}

/// Evaluates `cand` across `xs, ys, want` on the host in C++.
/// Returns `Ok(())` if all pass, or `Err(first_fail_idx)` on first mismatch.
pub fn filter_batch(cand: u64, len: u32, imms: &ImmConfig, xs: &[u64], ys: &[u64], want: &[u64]) -> Result<(), usize> {
    assert_eq!(xs.len(), ys.len());
    assert_eq!(xs.len(), want.len());
    let mut fail = 0u64;
    let passed = unsafe {
        chrorust_filter_batch(
            cand,
            len,
            imms,
            xs.as_ptr(),
            ys.as_ptr(),
            want.as_ptr(),
            xs.len() as u64,
            &mut fail,
        )
    };
    if passed == xs.len() as u64 {
        Ok(())
    } else {
        Err(fail as usize)
    }
}

pub fn format_cand(cand: u64, len: u32, imms: &ImmConfig) -> String {
    let mut buf = [0u8; 512];
    unsafe {
        chrorust_format(cand, len, imms, buf.as_mut_ptr() as *mut c_char, buf.len());
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}
