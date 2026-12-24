// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/bitmap-str.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_BITMAP_STR` instead of the C
//! implementation. The exported symbol names, prototypes and parsing /
//! printing behavior follow the upstream helpers.

use kernel::{bindings, prelude::*};

const BITS: usize = usize::BITS as usize;
const KSTRTOX_OVERFLOW: u32 = 1 << 31;

#[repr(C)]
struct Region {
    start: c_uint,
    off: c_uint,
    group_len: c_uint,
    end: c_uint,
    nbits: c_uint,
}

#[inline]
fn bits_to_longs(bits: usize) -> usize {
    bits / BITS + usize::from(bits % BITS != 0)
}

#[inline]
fn bits_to_u32(bits: c_int) -> c_int {
    (bits + 31) / 32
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
fn ctype_mask(c: u8) -> u8 {
    unsafe { *core::ptr::addr_of!(bindings::_ctype).cast::<u8>().add(c as usize) }
}

#[inline]
fn is_space(c: u8) -> bool {
    (ctype_mask(c) & 0x20) != 0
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

fn parse_integer_10(s: *const c_char, out: &mut u64) -> u32 {
    unsafe {
        let mut res: u64 = 0;
        let mut overflow = false;
        let mut rv: u32 = 0;

        loop {
            let c = *s.cast::<u8>().add(rv as usize);
            let val = if c >= b'0' && c <= b'9' {
                (c - b'0') as u64
            } else {
                break;
            };

            if (res & (!0u64 << 60)) != 0 {
                match res.checked_mul(10).and_then(|v| v.checked_add(val)) {
                    Some(v) => res = v,
                    None => {
                        res = u64::MAX;
                        overflow = true;
                    }
                }
            } else {
                res = res.wrapping_mul(10).wrapping_add(val);
            }
            rv += 1;
        }

        *out = res;
        rv | if overflow { KSTRTOX_OVERFLOW } else { 0 }
    }
}

unsafe fn bitmap_getnum(
    str_: *const c_char,
    num: &mut c_uint,
    lastbit: c_uint,
) -> Result<*const c_char, c_int> {
    unsafe {
        if *str_.cast::<u8>() == b'N' {
            *num = lastbit;
            return Ok(str_.add(1));
        }

        let mut n: u64 = 0;
        let len = parse_integer_10(str_, &mut n);
        if len == 0 {
            return Err(-(bindings::EINVAL as c_int));
        }
        if (len & KSTRTOX_OVERFLOW) != 0 || n > u32::MAX as u64 {
            return Err(-(bindings::EOVERFLOW as c_int));
        }

        *num = n as c_uint;
        Ok(str_.add(len as usize))
    }
}

#[inline]
fn end_of_str(c: u8) -> bool {
    c == 0 || c == b'\n'
}

#[inline]
fn __end_of_region(c: u8) -> bool {
    is_space(c) || c == b','
}

#[inline]
fn end_of_region(c: u8) -> bool {
    __end_of_region(c) || end_of_str(c)
}

unsafe fn bitmap_find_region(str_: *const c_char) -> *const c_char {
    unsafe {
        let mut p = str_;
        while __end_of_region(*p.cast::<u8>()) {
            p = p.add(1);
        }
        if end_of_str(*p.cast::<u8>()) {
            core::ptr::null()
        } else {
            p
        }
    }
}

unsafe fn bitmap_find_region_reverse(
    start: *const c_char,
    end: *const c_char,
) -> *const c_char {
    unsafe {
        let mut e = end;
        while (start as usize) <= (e as usize) && __end_of_region(*e.cast::<u8>()) {
            e = e.wrapping_sub(1);
        }
        e
    }
}

unsafe fn bitmap_parse_region(
    str_: *const c_char,
    r: &mut Region,
) -> Result<*const c_char, c_int> {
    unsafe {
        let lastbit = r.nbits.wrapping_sub(1);
        let mut p = str_;
        let mut is_all = true;
        for (i, expected) in b"all".iter().enumerate() {
            let c = *p.cast::<u8>().add(i);
            if c == 0 || c.to_ascii_lowercase() != *expected {
                is_all = false;
                break;
            }
        }

        let mut no_end = false;
        if is_all {
            r.start = 0;
            r.end = lastbit;
            p = p.add(3);
        } else {
            p = bitmap_getnum(p, &mut r.start, lastbit)?;
            if end_of_region(*p.cast::<u8>()) {
                no_end = true;
            } else {
                if *p.cast::<u8>() != b'-' {
                    return Err(-(bindings::EINVAL as c_int));
                }
                p = bitmap_getnum(p.add(1), &mut r.end, lastbit)?;
            }
        }

        if no_end {
            r.end = r.start;
            r.off = r.end.wrapping_add(1);
            r.group_len = r.end.wrapping_add(1);
            return Ok(if end_of_str(*p.cast::<u8>()) {
                core::ptr::null()
            } else {
                p
            });
        }

        if !end_of_region(*p.cast::<u8>()) {
            if *p.cast::<u8>() != b':' {
                return Err(-(bindings::EINVAL as c_int));
            }
            p = bitmap_getnum(p.add(1), &mut r.off, lastbit)?;
            if *p.cast::<u8>() != b'/' {
                return Err(-(bindings::EINVAL as c_int));
            }
            p = bitmap_getnum(p.add(1), &mut r.group_len, lastbit)?;
            if !end_of_region(*p.cast::<u8>()) {
                return Err(-(bindings::EINVAL as c_int));
            }
        } else {
            r.off = r.end.wrapping_add(1);
            r.group_len = r.end.wrapping_add(1);
        }

        Ok(if end_of_str(*p.cast::<u8>()) {
            core::ptr::null()
        } else {
            p
        })
    }
}

unsafe fn bitmap_set_region(r: &Region, bitmap: *mut c_ulong) {
    unsafe {
        let mut start = r.start;
        loop {
            let remain = r.end.wrapping_sub(start).wrapping_add(1);
            let len = core::cmp::min(remain, r.off);
            bindings::__bitmap_set(bitmap, start, len as c_int);

            let (next, overflow) = start.overflowing_add(r.group_len);
            if overflow || next > r.end {
                break;
            }
            start = next;
        }
    }
}

fn bitmap_check_region(r: &Region) -> c_int {
    if r.start > r.end || r.group_len == 0 || r.off > r.group_len {
        return -(bindings::EINVAL as c_int);
    }
    if r.end >= r.nbits {
        return -(bindings::ERANGE as c_int);
    }
    0
}

/// Convert a list-format ASCII string to a bitmap.
#[no_mangle]
pub extern "C" fn bitmap_parselist(
    buf: *const c_char,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    unsafe {
        let mut r = Region {
            start: 0,
            off: 0,
            group_len: 0,
            end: 0,
            nbits: nmaskbits as c_uint,
        };

        if nmaskbits > 0 {
            let words = bits_to_longs(nmaskbits as usize);
            core::ptr::write_bytes(maskp, 0, words);
        }

        let mut p = buf;
        while !p.is_null() {
            p = bitmap_find_region(p);
            if p.is_null() {
                return 0;
            }

            match bitmap_parse_region(p, &mut r) {
                Ok(next) => p = next,
                Err(err) => return err,
            }

            let ret = bitmap_check_region(&r);
            if ret != 0 {
                return ret;
            }

            bitmap_set_region(&r, maskp);
        }

        0
    }
}

/// Convert a user list-format ASCII string to a bitmap.
#[no_mangle]
pub extern "C" fn bitmap_parselist_user(
    ubuf: *const c_char,
    ulen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    unsafe {
        let buf = bindings::memdup_user_nul(ubuf.cast(), ulen as usize);
        if is_err_ptr(buf) {
            return ptr_err(buf);
        }

        let ret = bitmap_parselist(buf.cast(), maskp, nmaskbits);
        bindings::kfree(buf);
        ret
    }
}

unsafe fn bitmap_get_x32_reverse(
    start: *const c_char,
    end: *const c_char,
    num: *mut u32,
) -> Result<*const c_char, c_int> {
    unsafe {
        let mut ret: u32 = 0;
        let mut i: u32 = 0;
        let mut e = end;

        while i < 32 {
            let c = hex_to_bin(*e.cast::<u8>());
            if c < 0 {
                return Err(-(bindings::EINVAL as c_int));
            }
            ret |= (c as u32) << i;
            e = e.wrapping_sub(1);

            if (start as usize) > (e as usize) || __end_of_region(*e.cast::<u8>()) {
                *num = ret;
                return Ok(e);
            }
            i += 4;
        }

        if hex_to_bin(*e.cast::<u8>()) >= 0 {
            Err(-(bindings::EOVERFLOW as c_int))
        } else {
            Err(-(bindings::EINVAL as c_int))
        }
    }
}

/// Convert an ASCII hex string to a bitmap.
#[no_mangle]
pub extern "C" fn bitmap_parse(
    start: *const c_char,
    buflen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    unsafe {
        let mut end = bindings::strnchrnul(start, buflen as usize, b'\n' as c_int)
            .wrapping_sub(1) as *const c_char;
        let total = bits_to_u32(nmaskbits);
        let mut chunks = total;
        let bitmap = maskp as *mut u32;
        let mut chunk = 0i32;

        loop {
            end = bitmap_find_region_reverse(start, end);
            if (start as usize) > (end as usize) {
                break;
            }

            if chunks == 0 {
                return -(bindings::EOVERFLOW as c_int);
            }
            chunks -= 1;

            let idx = if cfg!(all(target_pointer_width = "64", target_endian = "big")) {
                (chunk ^ 1) as usize
            } else {
                chunk as usize
            };
            match bitmap_get_x32_reverse(start, end, bitmap.add(idx)) {
                Ok(prev) => end = prev,
                Err(err) => return err,
            }
            chunk += 1;
        }

        let unset_bit = (total - chunks) * 32;
        if unset_bit < nmaskbits {
            bindings::__bitmap_clear(maskp, unset_bit as c_uint, nmaskbits - unset_bit);
            return 0;
        }

        if bindings::_find_next_bit(maskp, unset_bit as c_ulong, nmaskbits as c_ulong)
            != unset_bit as c_ulong
        {
            return -(bindings::EOVERFLOW as c_int);
        }
        0
    }
}

/// Convert a user ASCII hex string to a bitmap.
#[no_mangle]
pub extern "C" fn bitmap_parse_user(
    ubuf: *const c_char,
    ulen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    unsafe {
        let buf = bindings::memdup_user_nul(ubuf.cast(), ulen as usize);
        if is_err_ptr(buf) {
            return ptr_err(buf);
        }

        let ret = bitmap_parse(buf.cast(), u32::MAX, maskp, nmaskbits);
        bindings::kfree(buf);
        ret
    }
}

unsafe fn bitmap_print_to_buf(
    list: bool,
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    mut off: bindings::loff_t,
    count: usize,
) -> c_int {
    unsafe {
        let fmt = if list {
            c"%*pbl\n".as_ptr().cast()
        } else {
            c"%*pb\n".as_ptr().cast()
        };

        let data = bindings::kasprintf(bindings::GFP_KERNEL, fmt, nmaskbits, maskp) as *mut c_char;
        if data.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        let len = bindings::strlen(data) + 1;
        let size = bindings::memory_read_from_buffer(
            buf.cast(),
            count,
            &mut off,
            data.cast(),
            len,
        );
        bindings::kfree(data.cast());
        size as c_int
    }
}

/// Print a bitmap in hexadecimal bitmask format into a buffer.
#[no_mangle]
pub extern "C" fn bitmap_print_bitmask_to_buf(
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: bindings::loff_t,
    count: usize,
) -> c_int {
    unsafe { bitmap_print_to_buf(false, buf, maskp, nmaskbits, off, count) }
}

/// Print a bitmap in decimal list format into a buffer.
#[no_mangle]
pub extern "C" fn bitmap_print_list_to_buf(
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: bindings::loff_t,
    count: usize,
) -> c_int {
    unsafe { bitmap_print_to_buf(true, buf, maskp, nmaskbits, off, count) }
}

#[kunit_tests(ferrix_bitmap_str)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    #[test]
    fn parselist_vectors() {
        unsafe {
            let mut map = [0usize; 2];

            let cases: [(&[u8], c_int, u64); 12] = [
                (b"0\0", 8, 0x1),
                (b"0-15\0", 32, 0xffff),
                (b"0-31:1/2\0", 32, 0x55555555),
                (b"1-31:1/2\0", 32, 0xaaaaaaaa),
                (b"0-31:1/4\0", 32, 0x11111111),
                (b"0-31:4/4\0", 32, 0xffffffff),
                (b"all\0", 32, 0xffffffff),
                (b"ALL:1/2\0", 32, 0x55555555),
                (b"N-N\0", 32, 0x80000000),
                (b"0-31:1/4,32-63:2/4\0", 64, 0x3333333311111111),
                (b"0-31:3/4,32-63:4/4\0", 64, 0xffffffff77777777),
                (b"0-N:1/3,1-N:1/3,2-N:1/3\0", 32, 0xffffffff),
            ];

            for (input, nbits, expected) in cases {
                let ret = bitmap_parselist(
                    input.as_ptr().cast(),
                    map.as_mut_ptr(),
                    nbits,
                );
                assert_eq!(ret, 0);
                assert_eq!(map[0], expected as usize);
            }

            for input in [b"\0".as_slice(), b"\n\0", b",, ,,  ,\0", b"  ,  ,\0"] {
                map[0] = 0xffff_ffff;
                let ret = bitmap_parselist(
                    input.as_ptr().cast(),
                    map.as_mut_ptr(),
                    64,
                );
                assert_eq!(ret, 0);
                assert_eq!(map[0], 0);
            }

            let errors: [(&[u8], c_int, c_int); 13] = [
                (b"al\0", 8, -(bindings::EINVAL as c_int)),
                (b"alll\0", 8, -(bindings::EINVAL as c_int)),
                (b"8-8\0", 8, -(bindings::ERANGE as c_int)),
                (b"10-1\0", 8, -(bindings::EINVAL as c_int)),
                (b"0-31:0\0", 32, -(bindings::EINVAL as c_int)),
                (b"0-31:0/0\0", 32, -(bindings::EINVAL as c_int)),
                (b"0-31:10/1\0", 32, -(bindings::EINVAL as c_int)),
                (b"0-98765432123456789:10/1\0", 8, -(bindings::EOVERFLOW as c_int)),
                (b"a-31\0", 8, -(bindings::EINVAL as c_int)),
                (b"0-a1\0", 8, -(bindings::EINVAL as c_int)),
                (b"0-\n\0", 8, -(bindings::EINVAL as c_int)),
                (b"0-7:1/2N\0", 8, -(bindings::EINVAL as c_int)),
                (b"0-7:1/2all\0", 8, -(bindings::EINVAL as c_int)),
            ];

            for (input, nbits, expected) in errors {
                let ret = bitmap_parselist(
                    input.as_ptr().cast(),
                    map.as_mut_ptr(),
                    nbits,
                );
                assert_eq!(ret, expected);
            }
        }
    }

    #[test]
    fn parse_vectors() {
        unsafe {
            let mut map = [0usize; 2];

            let ret = bitmap_parse(b"deadbeef,1,0\0".as_ptr().cast(), 96, map.as_mut_ptr(), 96);
            assert_eq!(ret, 0);
            assert_eq!(map[0], 0x0000_0001_0000_0000);
            assert_eq!(map[1], 0xdeadbeef);

            map = [0usize; 2];
            let ret = bitmap_parse(
                b"baadf00d,deadbeef,1,0\0".as_ptr().cast(),
                128,
                map.as_mut_ptr(),
                128,
            );
            assert_eq!(ret, 0);
            assert_eq!(map[0], 0x0000_0001_0000_0000);
            assert_eq!(map[1], 0xbaadf00d_deadbeef);

            map = [0usize; 2];
            let ret = bitmap_parse(
                b" , badf00d, ,, ,,deadbeef,1,0 , \0".as_ptr().cast(),
                124,
                map.as_mut_ptr(),
                124,
            );
            assert_eq!(ret, 0);
            assert_eq!(map[0], 0x0000_0001_0000_0000);
            assert_eq!(map[1], 0x0badf00d_deadbeef);

            map = [0usize; 2];
            let ret = bitmap_parse(b"1\0".as_ptr().cast(), 32, map.as_mut_ptr(), 33);
            assert_eq!(ret, 0);
            assert_eq!(map[0], 1);

            map = [0usize; 2];
            let ret = bitmap_parse(b"\0".as_ptr().cast(), 0, map.as_mut_ptr(), 32);
            assert_eq!(ret, 0);
            assert_eq!(map[0], 0);

            let errors: [(&[u8], c_int, c_int); 10] = [
                (b"goodfood,deadbeef,1,0\0", 128, -(bindings::EINVAL as c_int)),
                (b"3,0\0", 33, -(bindings::EOVERFLOW as c_int)),
                (b"123badf00d,deadbeef,1,0\0", 128, -(bindings::EOVERFLOW as c_int)),
                (b"badf00d,deadbeef,1,0\0", 90, -(bindings::EOVERFLOW as c_int)),
                (b"fbadf00d,deadbeef,1,0\0", 95, -(bindings::EOVERFLOW as c_int)),
                (b"badf00d,deadbeef,1,0\0", 100, -(bindings::EOVERFLOW as c_int)),
                (b"x12345678\0", 32, -(bindings::EINVAL as c_int)),
                (b"1g12345678\0", 64, -(bindings::EINVAL as c_int)),
                (b"0x0000000f\0", 64, -(bindings::EINVAL as c_int)),
                (b"123456789\0", 32, -(bindings::EOVERFLOW as c_int)),
            ];

            for (input, nbits, expected) in errors {
                let ret = bitmap_parse(
                    input.as_ptr().cast(),
                    u32::MAX,
                    map.as_mut_ptr(),
                    nbits,
                );
                assert_eq!(ret, expected);
            }
        }
    }

    #[test]
    fn print_vectors() {
        unsafe {
            let bitmap = [0x33333333_11111111usize];
            let mask = b"33333333,11111111\n";
            let list = b"0,4,8,12,16,20,24,28,32-33,36-37,40-41,44-45,48-49,52-53,56-57,60-61\n";
            let mut buf = [0u8; 256];

            let n = bitmap_print_bitmask_to_buf(
                buf.as_mut_ptr().cast(),
                bitmap.as_ptr(),
                64,
                0,
                buf.len(),
            );
            assert_eq!(n as usize, mask.len() + 1);
            assert_eq!(&buf[..mask.len()], mask);
            assert_eq!(buf[mask.len()], 0);

            let mut buf2 = [0u8; 256];
            let n = bitmap_print_list_to_buf(
                buf2.as_mut_ptr().cast(),
                bitmap.as_ptr(),
                64,
                0,
                buf2.len(),
            );
            assert_eq!(n as usize, list.len() + 1);
            assert_eq!(&buf2[..list.len()], list);
            assert_eq!(buf2[list.len()], 0);

            let mut buf3 = [0u8; 256];
            let n = bitmap_print_list_to_buf(
                buf3.as_mut_ptr().cast(),
                bitmap.as_ptr(),
                64,
                5,
                buf3.len(),
            );
            assert_eq!(n as usize, list.len() + 1 - 5);
            assert_eq!(&buf3[..list.len() - 5], &list[5..]);
            assert_eq!(buf3[list.len() - 5], 0);
        }
    }
}
