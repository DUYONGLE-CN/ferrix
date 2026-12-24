// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/string_helpers.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_STRING_HELPERS` instead of the C
//! implementation. The exported symbol names, prototypes and observable
//! behavior follow the upstream C helpers.

use kernel::{bindings, prelude::*};

const STRING_UNITS_MASK: u32 = 1;
const STRING_UNITS_NO_SPACE: u32 = 1 << 30;
const STRING_UNITS_NO_BYTES: u32 = 1 << 31;

const UNESCAPE_SPACE: u32 = 1 << 0;
const UNESCAPE_OCTAL: u32 = 1 << 1;
const UNESCAPE_HEX: u32 = 1 << 2;
const UNESCAPE_SPECIAL: u32 = 1 << 3;

const ESCAPE_SPACE: u32 = 1 << 0;
const ESCAPE_SPECIAL: u32 = 1 << 1;
const ESCAPE_NULL: u32 = 1 << 2;
const ESCAPE_OCTAL: u32 = 1 << 3;
const ESCAPE_NP: u32 = 1 << 4;
const ESCAPE_HEX: u32 = 1 << 5;
const ESCAPE_NA: u32 = 1 << 6;
const ESCAPE_NAP: u32 = 1 << 7;
const ESCAPE_APPEND: u32 = 1 << 8;

const UNITS_10: [&[u8]; 9] = [
    b"\0",
    b"k\0",
    b"M\0",
    b"G\0",
    b"T\0",
    b"P\0",
    b"E\0",
    b"Z\0",
    b"Y\0",
];

const UNITS_2: [&[u8]; 9] = [
    b"\0",
    b"Ki\0",
    b"Mi\0",
    b"Gi\0",
    b"Ti\0",
    b"Pi\0",
    b"Ei\0",
    b"Zi\0",
    b"Yi\0",
];

const UNITS_UNKNOWN: &[u8] = b"UNK\0";
const SUFFIX_BYTES: &[u8] = b"B\0";
const SUFFIX_EMPTY: &[u8] = b"\0";
const SEP_SPACE: &[u8] = b" \0";
const SEP_EMPTY: &[u8] = b"\0";

const ROUNDING: [u32; 3] = [500, 50, 5];
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

#[inline]
fn kmalloc_bytes(size: usize, gfp: bindings::gfp_t) -> *mut c_void {
    unsafe { bindings::__kmalloc_noprof(size, gfp) }
}

#[inline]
fn kmalloc_zeroed_bytes(size: usize, gfp: bindings::gfp_t) -> *mut c_void {
    unsafe { bindings::__kmalloc_noprof(size, gfp | bindings::__GFP_ZERO) }
}

#[inline]
fn is_err_ptr<T>(ptr: *const T) -> bool {
    let threshold = usize::MAX - (bindings::MAX_ERRNO as usize) + 1;
    (ptr as usize) >= threshold
}

#[inline]
fn ptr_err<T>(ptr: *const T) -> c_int {
    (ptr as usize as isize) as c_int
}

#[inline]
fn err_ptr(errno: u32) -> *mut *mut c_char {
    ((-(errno as isize)) as usize) as *mut *mut c_char
}

#[inline]
fn ctype_mask(c: u8) -> u8 {
    unsafe { *core::ptr::addr_of!(bindings::_ctype).cast::<u8>().add(c as usize) }
}

#[inline]
fn is_space(c: u8) -> bool {
    (ctype_mask(c) & 0x20) != 0
}

#[inline]
fn is_print(c: u8) -> bool {
    // _P | _U | _L | _D | _SP
    (ctype_mask(c) & (0x10 | 0x01 | 0x02 | 0x04 | 0x80)) != 0
}

#[inline]
fn is_ascii(c: u8) -> bool {
    c <= 0x7f
}

#[inline]
fn is_odigit(c: u8) -> bool {
    c >= b'0' && c <= b'7'
}

#[inline]
fn hex_to_bin(c: u8) -> c_int {
    match c {
        b'0'..=b'9' => (c - b'0') as c_int,
        b'a'..=b'f' => (c - b'a' + 10) as c_int,
        b'A'..=b'F' => (c - b'A' + 10) as c_int,
        _ => -1,
    }
}

#[inline]
unsafe fn c_str_eq(a: *const c_char, b: *const c_char) -> bool {
    unsafe {
        let mut i = 0usize;
        loop {
            let ca = *a.cast::<u8>().add(i);
            let cb = *b.cast::<u8>().add(i);
            if ca != cb {
                return false;
            }
            if ca == 0 {
                return true;
            }
            i += 1;
        }
    }
}

#[inline]
unsafe fn c_string_len(s: *const c_char) -> usize {
    unsafe { bindings::strlen(s) }
}

/// Format a size in decimal or binary units, matching `string_get_size()`.
#[no_mangle]
pub extern "C" fn string_get_size(
    mut size: u64,
    mut blk_size: u64,
    units: bindings::string_size_units,
    buf: *mut c_char,
    len: c_int,
) -> c_int {
    unsafe {
        let mut i = 0usize;
        let mut tmp = [0u8; 12];
        let units_base = units & STRING_UNITS_MASK;
        let divisor: u64 = if units_base == 1 { 1024 } else { 1000 };

        if blk_size == 0 {
            size = 0;
        }

        if size != 0 {
            while (blk_size >> 32) != 0 {
                blk_size /= divisor;
                i += 1;
            }
            while (size >> 32) != 0 {
                size /= divisor;
                i += 1;
            }

            size *= blk_size;

            let mut remainder: u32 = 0;
            while size >= divisor {
                remainder = (size % divisor) as u32;
                size /= divisor;
                i += 1;
            }

            let mut sf_cap = size;
            let mut j = 0usize;
            while sf_cap * 10 < 1000 {
                sf_cap *= 10;
                j += 1;
            }

            if units_base == 1 {
                remainder = (remainder * 1000) >> 10;
            }

            remainder += ROUNDING[j];
            if remainder >= 1000 {
                remainder -= 1000;
                size += 1;
            }

            if j != 0 {
                let _ = bindings::snprintf(
                    tmp.as_mut_ptr().cast(),
                    tmp.len(),
                    c".%03u".as_ptr().cast(),
                    remainder,
                );
                tmp[j + 1] = 0;
            }
        }

        let unit: &[u8] = if i >= UNITS_10.len() {
            UNITS_UNKNOWN
        } else if units_base == 1 {
            UNITS_2[i]
        } else {
            UNITS_10[i]
        };
        let separator = if (units & STRING_UNITS_NO_SPACE) != 0 {
            SEP_EMPTY
        } else {
            SEP_SPACE
        };
        let suffix = if (units & STRING_UNITS_NO_BYTES) != 0 {
            SUFFIX_EMPTY
        } else {
            SUFFIX_BYTES
        };

        bindings::snprintf(
            buf,
            len as usize,
            c"%u%s%s%s%s".as_ptr().cast(),
            size as u32,
            tmp.as_ptr().cast::<c_char>(),
            separator.as_ptr().cast::<c_char>(),
            unit.as_ptr().cast::<c_char>(),
            suffix.as_ptr().cast::<c_char>(),
        )
    }
}

/// Split a string into an allocated integer array, matching `parse_int_array()`.
#[no_mangle]
pub extern "C" fn parse_int_array(
    buf: *const c_char,
    _count: usize,
    array: *mut *mut c_int,
) -> c_int {
    unsafe {
        let mut nints: c_int = 0;
        bindings::get_options(buf, 0, &mut nints);
        if nints == 0 {
            return -(bindings::ENOENT as c_int);
        }

        let bytes = (nints as usize + 1) * core::mem::size_of::<c_int>();
        let ints = kmalloc_zeroed_bytes(bytes, bindings::GFP_KERNEL) as *mut c_int;
        if ints.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        bindings::get_options(buf, nints + 1, ints);
        *array = ints;
        0
    }
}

/// Allocate and parse an integer array from a user buffer.
#[no_mangle]
pub extern "C" fn parse_int_array_user(
    from: *const c_char,
    count: usize,
    array: *mut *mut c_int,
) -> c_int {
    unsafe {
        let buf = bindings::memdup_user_nul(from.cast(), count);
        if is_err_ptr(buf) {
            return ptr_err(buf);
        }

        let ret = parse_int_array(buf.cast(), count, array);
        bindings::kfree(buf);
        ret
    }
}

unsafe fn unescape_space(src: &mut *mut u8, dst: &mut *mut u8) -> bool {
    unsafe {
        let q = *src;
        let c = *q;
        let to = match c {
            b'n' => b'\n',
            b'r' => b'\r',
            b't' => b'\t',
            b'v' => 0x0b,
            b'f' => 0x0c,
            _ => return false,
        };
        **dst = to;
        *dst = (*dst).add(1);
        *src = q.add(1);
        true
    }
}

unsafe fn unescape_octal(src: &mut *mut u8, dst: &mut *mut u8) -> bool {
    unsafe {
        let start = *src;
        let mut q = start;
        if !is_odigit(*q) {
            return false;
        }
        let mut num = *q & 7;
        q = q.add(1);
        while num < 32 && is_odigit(*q) && ((q as usize) - (start as usize)) < 3 {
            num = (num << 3) + (*q & 7);
            q = q.add(1);
        }
        **dst = num;
        *dst = (*dst).add(1);
        *src = q;
        true
    }
}

unsafe fn unescape_hex(src: &mut *mut u8, dst: &mut *mut u8) -> bool {
    unsafe {
        let mut q = *src;
        if *q != b'x' {
            return false;
        }
        q = q.add(1);

        let digit = hex_to_bin(*q);
        if digit < 0 {
            return false;
        }
        let mut num = digit as u8;
        q = q.add(1);

        let digit2 = hex_to_bin(*q);
        if digit2 >= 0 {
            q = q.add(1);
            num = (num << 4) | digit2 as u8;
        }

        **dst = num;
        *dst = (*dst).add(1);
        *src = q;
        true
    }
}

unsafe fn unescape_special(src: &mut *mut u8, dst: &mut *mut u8) -> bool {
    unsafe {
        let q = *src;
        let to = match *q {
            b'"' => b'"',
            b'\\' => b'\\',
            b'a' => 0x07,
            b'e' => 0x1b,
            _ => return false,
        };
        **dst = to;
        *dst = (*dst).add(1);
        *src = q.add(1);
        true
    }
}

/// Unescape quoted characters, matching `string_unescape()`.
#[no_mangle]
pub extern "C" fn string_unescape(
    src: *mut c_char,
    dst: *mut c_char,
    mut size: usize,
    flags: u32,
) -> c_int {
    unsafe {
        let mut s = src.cast::<u8>();
        let mut d = dst.cast::<u8>();
        let dst_start = d;

        if size == 0 {
            size = usize::MAX;
        }

        while *s != 0 {
            size -= 1;
            if size == 0 {
                break;
            }

            if *s == b'\\' && *s.add(1) != 0 && size > 1 {
                s = s.add(1);
                size -= 1;

                if (flags & UNESCAPE_SPACE) != 0 && unescape_space(&mut s, &mut d) {
                    continue;
                }
                if (flags & UNESCAPE_OCTAL) != 0 && unescape_octal(&mut s, &mut d) {
                    continue;
                }
                if (flags & UNESCAPE_HEX) != 0 && unescape_hex(&mut s, &mut d) {
                    continue;
                }
                if (flags & UNESCAPE_SPECIAL) != 0 && unescape_special(&mut s, &mut d) {
                    continue;
                }

                *d = b'\\';
                d = d.add(1);
            }

            *d = *s;
            d = d.add(1);
            s = s.add(1);
        }

        *d = 0;
        ((d as usize) - (dst_start as usize)) as c_int
    }
}

#[inline]
unsafe fn escape_put(dst: *mut u8, osz: usize, pos: &mut usize, b: u8) {
    unsafe {
        if *pos < osz {
            *dst.add(*pos) = b;
        }
        *pos += 1;
    }
}

unsafe fn escape_passthrough(c: u8, dst: *mut u8, osz: usize, pos: &mut usize) -> bool {
    unsafe {
        escape_put(dst, osz, pos, c);
        true
    }
}

unsafe fn escape_space(c: u8, dst: *mut u8, osz: usize, pos: &mut usize) -> bool {
    unsafe {
        let to = match c {
            b'\n' => b'n',
            b'\r' => b'r',
            b'\t' => b't',
            0x0b => b'v',
            0x0c => b'f',
            _ => return false,
        };
        escape_put(dst, osz, pos, b'\\');
        escape_put(dst, osz, pos, to);
        true
    }
}

unsafe fn escape_special(c: u8, dst: *mut u8, osz: usize, pos: &mut usize) -> bool {
    unsafe {
        let to = match c {
            b'\\' => b'\\',
            0x07 => b'a',
            0x1b => b'e',
            b'"' => b'"',
            _ => return false,
        };
        escape_put(dst, osz, pos, b'\\');
        escape_put(dst, osz, pos, to);
        true
    }
}

unsafe fn escape_null(c: u8, dst: *mut u8, osz: usize, pos: &mut usize) -> bool {
    unsafe {
        if c != 0 {
            return false;
        }
        escape_put(dst, osz, pos, b'\\');
        escape_put(dst, osz, pos, b'0');
        true
    }
}

unsafe fn escape_octal(c: u8, dst: *mut u8, osz: usize, pos: &mut usize) -> bool {
    unsafe {
        escape_put(dst, osz, pos, b'\\');
        escape_put(dst, osz, pos, ((c >> 6) & 0x07) + b'0');
        escape_put(dst, osz, pos, ((c >> 3) & 0x07) + b'0');
        escape_put(dst, osz, pos, (c & 0x07) + b'0');
        true
    }
}

unsafe fn escape_hex(c: u8, dst: *mut u8, osz: usize, pos: &mut usize) -> bool {
    unsafe {
        escape_put(dst, osz, pos, b'\\');
        escape_put(dst, osz, pos, b'x');
        escape_put(dst, osz, pos, HEX_DIGITS[(c >> 4) as usize]);
        escape_put(dst, osz, pos, HEX_DIGITS[(c & 0x0f) as usize]);
        true
    }
}

/// Escape bytes in a memory buffer, matching `string_escape_mem()`.
#[no_mangle]
pub extern "C" fn string_escape_mem(
    src: *const c_char,
    isz: usize,
    dst: *mut c_char,
    osz: usize,
    flags: u32,
    only: *const c_char,
) -> c_int {
    unsafe {
        let src = src.cast::<u8>();
        let dst = dst.cast::<u8>();
        let is_dict = !only.is_null() && *only != 0;
        let is_append = (flags & ESCAPE_APPEND) != 0;
        let mut p = 0usize;
        let mut remaining = isz;
        let mut idx = 0usize;

        while remaining != 0 {
            remaining -= 1;
            let c = *src.add(idx);
            idx += 1;

            let in_dict = is_dict && !bindings::strchr(only, c as c_int).is_null();

            if !(is_append || in_dict) && is_dict
                && escape_passthrough(c, dst, osz, &mut p)
            {
                continue;
            }

            if !(is_append && in_dict)
                && is_ascii(c)
                && is_print(c)
                && (flags & ESCAPE_NAP) != 0
                && escape_passthrough(c, dst, osz, &mut p)
            {
                continue;
            }

            if !(is_append && in_dict)
                && is_print(c)
                && (flags & ESCAPE_NP) != 0
                && escape_passthrough(c, dst, osz, &mut p)
            {
                continue;
            }

            if !(is_append && in_dict)
                && is_ascii(c)
                && (flags & ESCAPE_NA) != 0
                && escape_passthrough(c, dst, osz, &mut p)
            {
                continue;
            }

            if (flags & ESCAPE_SPACE) != 0 && escape_space(c, dst, osz, &mut p) {
                continue;
            }

            if (flags & ESCAPE_SPECIAL) != 0 && escape_special(c, dst, osz, &mut p) {
                continue;
            }

            if (flags & ESCAPE_NULL) != 0 && escape_null(c, dst, osz, &mut p) {
                continue;
            }

            if (flags & ESCAPE_OCTAL) != 0 && escape_octal(c, dst, osz, &mut p) {
                continue;
            }

            if (flags & ESCAPE_HEX) != 0 && escape_hex(c, dst, osz, &mut p) {
                continue;
            }

            escape_passthrough(c, dst, osz, &mut p);
        }

        p as c_int
    }
}

/// Return an allocated escaped string, matching `kstrdup_quotable()`.
#[no_mangle]
pub extern "C" fn kstrdup_quotable(src: *const c_char, gfp: bindings::gfp_t) -> *mut c_char {
    unsafe {
        const ESC: &[u8] = b"\x0c\n\r\t\x0b\x07\x1b\\\"\0";

        if src.is_null() {
            return core::ptr::null_mut();
        }

        let slen = c_string_len(src);
        let dlen = string_escape_mem(
            src,
            slen,
            core::ptr::null_mut(),
            0,
            ESCAPE_HEX,
            ESC.as_ptr().cast(),
        ) as usize;

        let dst = kmalloc_bytes(dlen + 1, gfp) as *mut c_char;
        if dst.is_null() {
            return core::ptr::null_mut();
        }

        let n = string_escape_mem(
            src,
            slen,
            dst,
            dlen,
            ESCAPE_HEX,
            ESC.as_ptr().cast(),
        ) as usize;
        if n != dlen {
            bindings::__warn_printk(c"string_escape_mem: length changed during quoting\n".as_ptr().cast());
        }
        *dst.add(dlen) = 0;
        dst
    }
}

/// Return an allocated escaped process command line.
#[no_mangle]
pub extern "C" fn kstrdup_quotable_cmdline(
    task: *mut bindings::task_struct,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    unsafe {
        let buffer = kmalloc_bytes(bindings::PAGE_SIZE, bindings::GFP_KERNEL) as *mut c_char;
        if buffer.is_null() {
            return core::ptr::null_mut();
        }

        let mut res =
            bindings::get_cmdline(task, buffer, bindings::PAGE_SIZE as c_int - 1);
        *buffer.add(res as usize) = 0;

        loop {
            res -= 1;
            if res < 0 || *buffer.add(res as usize) != 0 {
                break;
            }
        }

        let mut i: c_int = 0;
        while i <= res {
            if *buffer.add(i as usize) == 0 {
                *buffer.add(i as usize) = b' ' as c_char;
            }
            i += 1;
        }

        let quoted = kstrdup_quotable(buffer, gfp);
        bindings::kfree(buffer.cast());
        quoted
    }
}

/// Return an allocated escaped path for a file.
#[no_mangle]
pub extern "C" fn kstrdup_quotable_file(
    file: *mut bindings::file,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    unsafe {
        if file.is_null() {
            return bindings::kstrdup(c"<unknown>".as_ptr().cast(), gfp);
        }

        let len = bindings::PATH_MAX as usize + 11;
        let temp = kmalloc_bytes(len, bindings::GFP_KERNEL) as *mut c_char;
        if temp.is_null() {
            return bindings::kstrdup(c"<no_memory>".as_ptr().cast(), gfp);
        }

        let pathname = bindings::file_path(file, temp, len as c_int);
        let out = if is_err_ptr(pathname) {
            bindings::kstrdup(c"<too_long>".as_ptr().cast(), gfp)
        } else {
            kstrdup_quotable(pathname, gfp)
        };
        bindings::kfree(temp.cast());
        out
    }
}

/// Duplicate a string and replace all occurrences of one character.
#[no_mangle]
pub extern "C" fn kstrdup_and_replace(
    src: *const c_char,
    old: c_char,
    new: c_char,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    unsafe {
        let dst = bindings::kstrdup(src, gfp);
        if dst.is_null() {
            return core::ptr::null_mut();
        }
        strreplace(dst, old, new)
    }
}

/// Allocate and fill an array of sequential strings named prefix-N.
#[no_mangle]
pub extern "C" fn kasprintf_strarray(
    gfp: bindings::gfp_t,
    prefix: *const c_char,
    n: usize,
) -> *mut *mut c_char {
    unsafe {
        let bytes = match n.checked_mul(core::mem::size_of::<*mut c_char>()) {
            Some(bytes) => bytes,
            None => return core::ptr::null_mut(),
        };

        let names = kmalloc_zeroed_bytes(bytes, gfp) as *mut *mut c_char;
        if names.is_null() {
            return core::ptr::null_mut();
        }

        let mut i = 0usize;
        while i < n {
            let name = bindings::kasprintf(gfp, c"%s-%zu".as_ptr().cast(), prefix, i);
            *names.add(i) = name;
            if name.is_null() {
                kfree_strarray(names, i);
                return core::ptr::null_mut();
            }
            i += 1;
        }

        names
    }
}

/// Free an array of dynamically allocated strings and the array itself.
#[no_mangle]
pub extern "C" fn kfree_strarray(array: *mut *mut c_char, n: usize) {
    unsafe {
        if array.is_null() {
            return;
        }

        let mut i = 0usize;
        while i < n {
            bindings::kfree((*array.add(i)).cast());
            i += 1;
        }
        bindings::kfree(array.cast());
    }
}

#[repr(C)]
struct StrArray {
    array: *mut *mut c_char,
    n: usize,
}

unsafe extern "C" fn devm_kfree_strarray(_dev: *mut bindings::device, res: *mut c_void) {
    unsafe {
        if res.is_null() {
            return;
        }
        let ptr = res as *mut StrArray;
        kfree_strarray((*ptr).array, (*ptr).n);
    }
}

/// Device-managed variant of `kasprintf_strarray()`.
#[no_mangle]
pub extern "C" fn devm_kasprintf_strarray(
    dev: *mut bindings::device,
    prefix: *const c_char,
    n: usize,
) -> *mut *mut c_char {
    unsafe {
        let ptr = bindings::__devres_alloc_node(
            Some(devm_kfree_strarray),
            core::mem::size_of::<StrArray>(),
            bindings::GFP_KERNEL,
            bindings::NUMA_NO_NODE,
            c"devm_kfree_strarray".as_ptr().cast(),
        ) as *mut StrArray;
        if ptr.is_null() {
            return err_ptr(bindings::ENOMEM);
        }

        (*ptr).n = n;
        (*ptr).array = kasprintf_strarray(bindings::GFP_KERNEL, prefix, n);
        if (*ptr).array.is_null() {
            bindings::devres_free(ptr.cast());
            return err_ptr(bindings::ENOMEM);
        }

        bindings::devres_add(dev, ptr.cast());
        (*ptr).array
    }
}

/// Return a pointer to the first non-whitespace character.
#[no_mangle]
pub extern "C" fn skip_spaces(str_: *const c_char) -> *mut c_char {
    unsafe {
        let mut p = str_.cast::<u8>();
        while is_space(*p) {
            p = p.add(1);
        }
        p as *mut c_char
    }
}

/// Remove leading and trailing whitespace in place.
#[no_mangle]
pub extern "C" fn strim(s: *mut c_char) -> *mut c_char {
    unsafe {
        let size = c_string_len(s);
        if size == 0 {
            return s;
        }

        let bytes = s.cast::<u8>();
        let mut end = size - 1;
        loop {
            if !is_space(*bytes.add(end)) {
                *bytes.add(end + 1) = 0;
                break;
            }
            if end == 0 {
                *bytes = 0;
                return s;
            }
            end -= 1;
        }

        skip_spaces(s)
    }
}

/// Compare two strings treating a trailing newline as optional.
#[no_mangle]
pub extern "C" fn sysfs_streq(s1: *const c_char, s2: *const c_char) -> bool {
    unsafe {
        let a = s1.cast::<u8>();
        let b = s2.cast::<u8>();
        let mut i = 0usize;

        while *a.add(i) != 0 && *a.add(i) == *b.add(i) {
            i += 1;
        }

        let ca = *a.add(i);
        let cb = *b.add(i);
        if ca == cb {
            return true;
        }
        if ca == 0 && cb == b'\n' && *b.add(i + 1) == 0 {
            return true;
        }
        if ca == b'\n' && *a.add(i + 1) == 0 && cb == 0 {
            return true;
        }
        false
    }
}

/// Find an exact string match in a string array.
#[no_mangle]
pub extern "C" fn match_string(
    array: *const *const c_char,
    n: usize,
    string: *const c_char,
) -> c_int {
    unsafe {
        let mut index = 0usize;
        while index < n {
            let item = *array.add(index);
            if item.is_null() {
                break;
            }
            if c_str_eq(item, string) {
                return index as c_int;
            }
            index += 1;
        }
        -(bindings::EINVAL as c_int)
    }
}

/// Find a sysfs-style string match in a string array.
#[allow(non_snake_case)]
#[no_mangle]
pub extern "C" fn __sysfs_match_string(
    array: *const *const c_char,
    n: usize,
    string: *const c_char,
) -> c_int {
    unsafe {
        let mut index = 0usize;
        while index < n {
            let item = *array.add(index);
            if item.is_null() {
                break;
            }
            if sysfs_streq(item, string) {
                return index as c_int;
            }
            index += 1;
        }
        -(bindings::EINVAL as c_int)
    }
}

/// Replace every occurrence of one character in a NUL-terminated string.
#[no_mangle]
pub extern "C" fn strreplace(str_: *mut c_char, old: c_char, new: c_char) -> *mut c_char {
    unsafe {
        let mut s = str_.cast::<u8>();
        let old = old as u8;
        let new = new as u8;
        while *s != 0 {
            if *s == old {
                *s = new;
            }
            s = s.add(1);
        }
        str_
    }
}

/// Copy a buffer and pad the remaining destination bytes.
#[no_mangle]
pub extern "C" fn memcpy_and_pad(
    dest: *mut c_void,
    dest_len: usize,
    src: *const c_void,
    count: usize,
    pad: c_int,
) {
    unsafe {
        let dest = dest.cast::<u8>();
        let src = src.cast::<u8>();
        if dest_len > count {
            core::ptr::copy(src, dest, count);
            core::ptr::write_bytes(dest.add(count), pad as u8, dest_len - count);
        } else {
            core::ptr::copy(src, dest, dest_len);
        }
    }
}

#[kunit_tests(ferrix_string_helpers)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    unsafe fn assert_c_buf_eq(buf: *const c_char, expected: &[u8]) {
        unsafe {
            let p = buf.cast::<u8>();
            let mut i = 0usize;
            while i < expected.len() {
                assert_eq!(*p.add(i), expected[i]);
                i += 1;
            }
            assert_eq!(*p.add(expected.len()), 0);
        }
    }

    #[test]
    fn string_get_size_vectors() {
        unsafe {
            let mut buf10 = [0u8; 16];
            let mut buf2 = [0u8; 16];
            let cases: [(u64, u64, &[u8], &[u8]); 9] = [
                (0, 512, b"0 B", b"0 B"),
                (1, 512, b"512 B", b"512 B"),
                (1100, 1, b"1.10 kB", b"1.07 KiB"),
                (16384, 512, b"8.39 MB", b"8.00 MiB"),
                (500118192, 512, b"256 GB", b"238 GiB"),
                (8192, 4096, b"33.6 MB", b"32.0 MiB"),
                (3000, 1900, b"5.70 MB", b"5.44 MiB"),
                (u64::MAX, 4096, b"75.6 ZB", b"64.0 ZiB"),
                (4096, u64::MAX, b"75.6 ZB", b"64.0 ZiB"),
            ];

            for (size, blk_size, exp10, exp2) in cases {
                string_get_size(
                    size,
                    blk_size,
                    bindings::string_size_units_STRING_UNITS_10,
                    buf10.as_mut_ptr(),
                    buf10.len() as c_int,
                );
                string_get_size(
                    size,
                    blk_size,
                    bindings::string_size_units_STRING_UNITS_2,
                    buf2.as_mut_ptr(),
                    buf2.len() as c_int,
                );
                assert_c_buf_eq(buf10.as_ptr().cast(), exp10);
                assert_c_buf_eq(buf2.as_ptr().cast(), exp2);
            }

            string_get_size(
                1100,
                1,
                STRING_UNITS_10_FOR_TEST,
                buf10.as_mut_ptr(),
                buf10.len() as c_int,
            );
            assert_c_buf_eq(buf10.as_ptr().cast(), b"1.10 kB");

            string_get_size(
                1100,
                1,
                STRING_UNITS_10_FOR_TEST | STRING_UNITS_NO_SPACE,
                buf10.as_mut_ptr(),
                buf10.len() as c_int,
            );
            assert_c_buf_eq(buf10.as_ptr().cast(), b"1.10kB");

            string_get_size(
                1100,
                1,
                STRING_UNITS_10_FOR_TEST | STRING_UNITS_NO_BYTES,
                buf10.as_mut_ptr(),
                buf10.len() as c_int,
            );
            assert_c_buf_eq(buf10.as_ptr().cast(), b"1.10 k");

            string_get_size(
                1100,
                1,
                STRING_UNITS_10_FOR_TEST | STRING_UNITS_NO_SPACE | STRING_UNITS_NO_BYTES,
                buf10.as_mut_ptr(),
                buf10.len() as c_int,
            );
            assert_c_buf_eq(buf10.as_ptr().cast(), b"1.10k");
        }
    }

    const STRING_UNITS_10_FOR_TEST: u32 = 0;

    #[test]
    fn string_unescape_flags_and_inplace() {
        unsafe {
            let input = b"\\n\\t\\x41\\101\\\"\\\\\\a\\e\0";
            let expected = [
                b'\n', b'\t', b'A', b'A', b'"', b'\\', 0x07, 0x1b,
            ];
            let flags = UNESCAPE_SPACE | UNESCAPE_OCTAL | UNESCAPE_HEX | UNESCAPE_SPECIAL;
            let mut dst = [0u8; 64];

            let n = string_unescape(
                input.as_ptr() as *mut c_char,
                dst.as_mut_ptr().cast(),
                dst.len(),
                flags,
            ) as usize;
            assert_eq!(n, expected.len());
            assert_eq!(&dst[..n], &expected[..]);
            assert_eq!(dst[n], 0);

            let mut inplace = [0u8; 64];
            inplace[..input.len()].copy_from_slice(input);
            let n = string_unescape(
                inplace.as_mut_ptr().cast(),
                inplace.as_mut_ptr().cast(),
                0,
                flags,
            ) as usize;
            assert_eq!(n, expected.len());
            assert_eq!(&inplace[..n], &expected[..]);
            assert_eq!(inplace[n], 0);

            let invalid = b"\\q\0";
            let n = string_unescape(
                invalid.as_ptr() as *mut c_char,
                dst.as_mut_ptr().cast(),
                dst.len(),
                flags,
            ) as usize;
            assert_eq!(n, 2);
            assert_eq!(&dst[..2], b"\\q");
            assert_eq!(dst[2], 0);
        }
    }

    #[test]
    fn string_escape_mem_modes_and_overflow() {
        unsafe {
            let mut out = [0u8; 64];

            let input = [b' ', b'\n'];
            let n = string_escape_mem(
                input.as_ptr().cast(),
                input.len(),
                out.as_mut_ptr().cast(),
                out.len(),
                ESCAPE_SPACE | ESCAPE_OCTAL,
                core::ptr::null(),
            ) as usize;
            assert_eq!(&out[..n], b"\\040\\n");

            let input = [b' ', b'A'];
            let n = string_escape_mem(
                input.as_ptr().cast(),
                input.len(),
                out.as_mut_ptr().cast(),
                out.len(),
                ESCAPE_NP | ESCAPE_HEX,
                core::ptr::null(),
            ) as usize;
            assert_eq!(&out[..n], b" A");

            let input = [b' ', b'\n', b'A'];
            let n = string_escape_mem(
                input.as_ptr().cast(),
                input.len(),
                out.as_mut_ptr().cast(),
                out.len(),
                ESCAPE_NP | ESCAPE_HEX,
                core::ptr::null(),
            ) as usize;
            assert_eq!(&out[..n], b" \\x0aA");

            let input = b"a b\0";
            let only = b" \0";
            let n = string_escape_mem(
                input.as_ptr().cast(),
                3,
                out.as_mut_ptr().cast(),
                out.len(),
                ESCAPE_HEX,
                only.as_ptr().cast(),
            ) as usize;
            assert_eq!(&out[..n], b"a\\x20b");

            let needed = string_escape_mem(
                input.as_ptr().cast(),
                3,
                core::ptr::null_mut(),
                0,
                ESCAPE_HEX,
                only.as_ptr().cast(),
            );
            assert_eq!(needed as usize, n);

            let n = string_escape_mem(
                input.as_ptr().cast(),
                3,
                out.as_mut_ptr().cast(),
                2,
                ESCAPE_HEX,
                only.as_ptr().cast(),
            );
            assert_eq!(n as usize, needed as usize);
            assert_eq!(&out[..2], b"a\\");
        }
    }

    #[test]
    fn parse_int_array_and_string_basics() {
        unsafe {
            let text = b"1,2,3\0";
            let mut array: *mut c_int = core::ptr::null_mut();
            let ret = parse_int_array(text.as_ptr().cast(), text.len(), &mut array);
            assert_eq!(ret, 0);
            assert!(!array.is_null());
            assert_eq!(*array, 3);
            assert_eq!(*array.add(1), 1);
            assert_eq!(*array.add(2), 2);
            assert_eq!(*array.add(3), 3);
            bindings::kfree(array.cast());

            let bad = b"not-numbers\0";
            let mut none: *mut c_int = core::ptr::null_mut();
            let ret = parse_int_array(bad.as_ptr().cast(), bad.len(), &mut none);
            assert_eq!(ret, -(bindings::ENOENT as c_int));
            assert!(none.is_null());

            let sp = b"  hi\0";
            let p = skip_spaces(sp.as_ptr().cast());
            assert_c_buf_eq(p, b"hi");

            let mut trim = *b"  hi  \0";
            let p = strim(trim.as_mut_ptr().cast());
            assert_c_buf_eq(p, b"hi");
            assert_eq!(trim[4], 0);

            assert!(sysfs_streq(c"abc".as_ptr().cast(), c"abc".as_ptr().cast()));
            assert!(sysfs_streq(c"abc\n".as_ptr().cast(), c"abc".as_ptr().cast()));
            assert!(sysfs_streq(c"abc".as_ptr().cast(), c"abc\n".as_ptr().cast()));
            assert!(!sysfs_streq(c"abc".as_ptr().cast(), c"abd".as_ptr().cast()));

            let items: [*const c_char; 3] = [
                c"foo".as_ptr().cast(),
                c"bar".as_ptr().cast(),
                core::ptr::null(),
            ];
            assert_eq!(match_string(items.as_ptr().cast(), 3, c"bar".as_ptr().cast()), 1);
            assert_eq!(
                match_string(items.as_ptr().cast(), 3, c"baz".as_ptr().cast()),
                -(bindings::EINVAL as c_int)
            );
            assert_eq!(__sysfs_match_string(items.as_ptr().cast(), 3, c"foo\n".as_ptr().cast()), 0);

            let mut s = *b"a-b-c\0";
            strreplace(s.as_mut_ptr().cast(), b'-' as c_char, b'_' as c_char);
            assert_eq!(&s, b"a_b_c\0");

            let mut dest = [0xffu8; 8];
            let src = b"abc";
            memcpy_and_pad(
                dest.as_mut_ptr().cast(),
                6,
                src.as_ptr().cast(),
                src.len(),
                b'x' as c_int,
            );
            assert_eq!(&dest[..6], b"abcxxx");
            assert_eq!(dest[6], 0xff);

            let mut dest2 = [0xffu8; 8];
            memcpy_and_pad(
                dest2.as_mut_ptr().cast(),
                2,
                src.as_ptr().cast(),
                src.len(),
                b'x' as c_int,
            );
            assert_eq!(&dest2[..2], b"ab");
            assert_eq!(dest2[2], 0xff);
        }
    }

    #[test]
    fn allocated_string_helpers() {
        unsafe {
            let quoted = kstrdup_quotable(c"a\nb".as_ptr().cast(), bindings::GFP_KERNEL);
            assert!(!quoted.is_null());
            assert_c_buf_eq(quoted, b"a\\x0ab");
            bindings::kfree(quoted.cast());

            let replaced = kstrdup_and_replace(
                c"a-b".as_ptr().cast(),
                b'-' as c_char,
                b'_' as c_char,
                bindings::GFP_KERNEL,
            );
            assert!(!replaced.is_null());
            assert_c_buf_eq(replaced, b"a_b");
            bindings::kfree(replaced.cast());

            let arr = kasprintf_strarray(bindings::GFP_KERNEL, c"p".as_ptr().cast(), 3);
            assert!(!arr.is_null());
            assert_c_buf_eq(*arr, b"p-0");
            assert_c_buf_eq(*arr.add(1), b"p-1");
            assert_c_buf_eq(*arr.add(2), b"p-2");
            kfree_strarray(arr, 3);
        }
    }
}
