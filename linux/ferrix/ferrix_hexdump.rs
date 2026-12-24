// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/hexdump.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_HEXDUMP` instead of the C
//! implementation. It keeps the exported hex tables and helper ABIs.

use kernel::{bindings, prelude::*};

/// Lower-case hexadecimal digits.
#[no_mangle]
pub static hex_asc: [c_char; 17] = *b"0123456789abcdef\0";

/// Upper-case hexadecimal digits.
#[no_mangle]
pub static hex_asc_upper: [c_char; 17] = *b"0123456789ABCDEF\0";

#[inline]
fn ctype_mask(c: u8) -> u8 {
    unsafe { *core::ptr::addr_of!(bindings::_ctype).cast::<u8>().add(c as usize) }
}

#[inline]
fn is_print(c: u8) -> bool {
    (ctype_mask(c) & (0x10 | 0x01 | 0x02 | 0x04 | 0x80)) != 0
}

#[inline]
fn is_ascii(c: u8) -> bool {
    c <= 0x7f
}

/// Convert one hexadecimal character to its value.
#[no_mangle]
pub extern "C" fn hex_to_bin(ch: u8) -> c_int {
    let ch_i = ch as i32;
    let cu_i = (ch & 0xdf) as i32;

    let digit_mask = (((ch_i.wrapping_sub(b'9' as i32).wrapping_sub(1))
        & ((b'0' as i32) - 1 - ch_i)) as u32
        >> 8) as i32;
    let alpha_mask = (((cu_i.wrapping_sub(b'F' as i32).wrapping_sub(1))
        & ((b'A' as i32) - 1 - cu_i)) as u32
        >> 8) as i32;

    -1 + ((ch_i - b'0' as i32 + 1) & digit_mask)
        + ((cu_i - b'A' as i32 + 11) & alpha_mask)
}

/// Convert an ASCII hexadecimal string to binary bytes.
#[no_mangle]
pub extern "C" fn hex2bin(
    mut dst: *mut u8,
    mut src: *const c_char,
    mut count: usize,
) -> c_int {
    unsafe {
        while count != 0 {
            count -= 1;

            let hi = hex_to_bin(*src.cast::<u8>());
            if hi < 0 {
                return -(bindings::EINVAL as c_int);
            }
            let lo = hex_to_bin(*src.cast::<u8>().add(1));
            if lo < 0 {
                return -(bindings::EINVAL as c_int);
            }

            *dst = ((hi << 4) | lo) as u8;
            dst = dst.add(1);
            src = src.add(2);
        }
        0
    }
}

/// Convert binary bytes to an ASCII hexadecimal string.
#[no_mangle]
pub extern "C" fn bin2hex(
    mut dst: *mut c_char,
    src: *const c_void,
    mut count: usize,
) -> *mut c_char {
    unsafe {
        let mut src = src.cast::<u8>();
        while count != 0 {
            count -= 1;
            let ch = *src;
            *dst = hex_asc[(ch >> 4) as usize];
            *dst.add(1) = hex_asc[(ch & 0x0f) as usize];
            dst = dst.add(2);
            src = src.add(1);
        }
        dst
    }
}

#[inline]
fn overflow_value(ascii: bool, ascii_column: c_int, len: usize, groupsize: c_int, ngroups: c_int) -> c_int {
    if ascii {
        ascii_column + len as c_int
    } else {
        (groupsize * 2 + 1) * ngroups - 1
    }
}

#[inline]
unsafe fn overflow2(
    linebuf: *mut c_char,
    lx: c_int,
    ascii: bool,
    ascii_column: c_int,
    len: usize,
    groupsize: c_int,
    ngroups: c_int,
) -> c_int {
    unsafe {
        *linebuf.add(lx as usize) = 0;
        overflow_value(ascii, ascii_column, len, groupsize, ngroups)
    }
}

/// Convert one line of binary data to a hex (and optional ASCII) buffer.
#[no_mangle]
pub extern "C" fn hex_dump_to_buffer(
    buf: *const c_void,
    mut len: usize,
    rowsize: c_int,
    mut groupsize: c_int,
    linebuf: *mut c_char,
    linebuflen: usize,
    ascii: bool,
) -> c_int {
    unsafe {
        let mut rowsize = rowsize;
        if rowsize != 16 && rowsize != 32 {
            rowsize = 16;
        }
        if len > rowsize as usize {
            len = rowsize as usize;
        }
        if groupsize <= 0 || (groupsize & (groupsize - 1)) != 0 || groupsize > 8 {
            groupsize = 1;
        }
        if len % (groupsize as usize) != 0 {
            groupsize = 1;
        }

        let ngroups = len as c_int / groupsize;
        let ascii_column = rowsize * 2 + rowsize / groupsize + 1;

        if linebuflen == 0 {
            return overflow_value(ascii, ascii_column, len, groupsize, ngroups);
        }
        if len == 0 {
            *linebuf = 0;
            return 0;
        }

        let ptr = buf.cast::<u8>();
        let mut lx: c_int = 0;

        if groupsize == 8 {
            let base = ptr.cast::<u64>();
            for j in 0..ngroups {
                let val = core::ptr::read_unaligned(base.add(j as usize));
                let sep: *const c_char = if j != 0 {
                    c" ".as_ptr().cast()
                } else {
                    c"".as_ptr().cast()
                };
                let ret = bindings::snprintf(
                    linebuf.add(lx as usize),
                    linebuflen - lx as usize,
                    c"%s%16.16llx".as_ptr().cast(),
                    sep,
                    val,
                );
                if ret < 0 || ret as usize >= linebuflen - lx as usize {
                    return overflow_value(ascii, ascii_column, len, groupsize, ngroups);
                }
                lx += ret;
            }
        } else if groupsize == 4 {
            let base = ptr.cast::<u32>();
            for j in 0..ngroups {
                let val = core::ptr::read_unaligned(base.add(j as usize));
                let sep: *const c_char = if j != 0 {
                    c" ".as_ptr().cast()
                } else {
                    c"".as_ptr().cast()
                };
                let ret = bindings::snprintf(
                    linebuf.add(lx as usize),
                    linebuflen - lx as usize,
                    c"%s%8.8x".as_ptr().cast(),
                    sep,
                    val,
                );
                if ret < 0 || ret as usize >= linebuflen - lx as usize {
                    return overflow_value(ascii, ascii_column, len, groupsize, ngroups);
                }
                lx += ret;
            }
        } else if groupsize == 2 {
            let base = ptr.cast::<u16>();
            for j in 0..ngroups {
                let val = core::ptr::read_unaligned(base.add(j as usize));
                let sep: *const c_char = if j != 0 {
                    c" ".as_ptr().cast()
                } else {
                    c"".as_ptr().cast()
                };
                let ret = bindings::snprintf(
                    linebuf.add(lx as usize),
                    linebuflen - lx as usize,
                    c"%s%4.4x".as_ptr().cast(),
                    sep,
                    val as c_uint,
                );
                if ret < 0 || ret as usize >= linebuflen - lx as usize {
                    return overflow_value(ascii, ascii_column, len, groupsize, ngroups);
                }
                lx += ret;
            }
        } else {
            for j in 0..len {
                if linebuflen < lx as usize + 2 {
                    return overflow2(linebuf, lx, ascii, ascii_column, len, groupsize, ngroups);
                }
                let ch = *ptr.add(j);
                *linebuf.add(lx as usize) = hex_asc[(ch >> 4) as usize];
                lx += 1;
                if linebuflen < lx as usize + 2 {
                    return overflow2(linebuf, lx, ascii, ascii_column, len, groupsize, ngroups);
                }
                *linebuf.add(lx as usize) = hex_asc[(ch & 0x0f) as usize];
                lx += 1;
                if linebuflen < lx as usize + 2 {
                    return overflow2(linebuf, lx, ascii, ascii_column, len, groupsize, ngroups);
                }
                *linebuf.add(lx as usize) = b' ' as c_char;
                lx += 1;
            }
            if len != 0 {
                lx -= 1;
            }
        }

        if !ascii {
            *linebuf.add(lx as usize) = 0;
            return lx;
        }

        while lx < ascii_column {
            if linebuflen < lx as usize + 2 {
                return overflow2(linebuf, lx, ascii, ascii_column, len, groupsize, ngroups);
            }
            *linebuf.add(lx as usize) = b' ' as c_char;
            lx += 1;
        }

        for j in 0..len {
            if linebuflen < lx as usize + 2 {
                return overflow2(linebuf, lx, ascii, ascii_column, len, groupsize, ngroups);
            }
            let ch = *ptr.add(j);
            *linebuf.add(lx as usize) = if is_ascii(ch) && is_print(ch) {
                ch as c_char
            } else {
                b'.' as c_char
            };
            lx += 1;
        }

        *linebuf.add(lx as usize) = 0;
        lx
    }
}

/// Print a hex dump of a buffer to the kernel log.
#[no_mangle]
pub extern "C" fn print_hex_dump(
    level: *const c_char,
    prefix_str: *const c_char,
    prefix_type: c_int,
    rowsize: c_int,
    groupsize: c_int,
    buf: *const c_void,
    len: usize,
    ascii: bool,
) {
    unsafe {
        let mut rowsize = rowsize;
        if rowsize != 16 && rowsize != 32 {
            rowsize = 16;
        }

        let ptr = buf.cast::<u8>();
        let mut remaining = len as c_int;
        let mut linebuf = [0u8; 32 * 3 + 2 + 32 + 1];
        let mut i = 0usize;

        while i < len {
            let linelen = core::cmp::min(remaining, rowsize);
            remaining -= rowsize;

            hex_dump_to_buffer(
                ptr.add(i).cast(),
                linelen as usize,
                rowsize,
                groupsize,
                linebuf.as_mut_ptr().cast(),
                linebuf.len(),
                ascii,
            );

            match prefix_type as u32 {
                bindings::DUMP_PREFIX_ADDRESS => {
                    bindings::_printk(
                        c"%s%s%p: %s\n".as_ptr().cast(),
                        level,
                        prefix_str,
                        ptr.add(i).cast::<c_void>(),
                        linebuf.as_ptr(),
                    );
                }
                bindings::DUMP_PREFIX_OFFSET => {
                    bindings::_printk(
                        c"%s%s%.8x: %s\n".as_ptr().cast(),
                        level,
                        prefix_str,
                        i as c_uint,
                        linebuf.as_ptr(),
                    );
                }
                _ => {
                    bindings::_printk(
                        c"%s%s%s\n".as_ptr().cast(),
                        level,
                        prefix_str,
                        linebuf.as_ptr(),
                    );
                }
            }

            i += rowsize as usize;
        }
    }
}

#[kunit_tests(ferrix_hexdump)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    fn expected_hex_value(ch: u8) -> c_int {
        match ch {
            b'0'..=b'9' => (ch - b'0') as c_int,
            b'a'..=b'f' => (ch - b'a' + 10) as c_int,
            b'A'..=b'F' => (ch - b'A' + 10) as c_int,
            _ => -1,
        }
    }

    #[test]
    fn hex_conversions() {
        unsafe {
            for c in 0u8..=255 {
                assert_eq!(hex_to_bin(c), expected_hex_value(c));
            }

            let mut out = [0u8; 8];
            let ret = hex2bin(
                out.as_mut_ptr(),
                b"48656c6c6f\0".as_ptr().cast(),
                5,
            );
            assert_eq!(ret, 0);
            assert_eq!(&out[..5], b"Hello");

            out = [0xaa; 8];
            let ret = hex2bin(out.as_mut_ptr(), b"0g\0".as_ptr().cast(), 1);
            assert_eq!(ret, -(bindings::EINVAL as c_int));
            assert_eq!(out[0], 0xaa);

            let mut ascii = [0u8; 16];
            let end = bin2hex(
                ascii.as_mut_ptr().cast(),
                b"\x00\x0f\xa5\xff".as_ptr().cast(),
                4,
            );
            assert_eq!((end as *const u8).offset_from(ascii.as_ptr()) as usize, 8);
            assert_eq!(&ascii[..8], b"000fa5ff");
        }
    }

    #[test]
    fn hex_dump_vectors() {
        unsafe {
            let mut line = [0u8; 256];
            let data = b"ABCDEFGHIJKLMNOP";
            let ret = hex_dump_to_buffer(
                data.as_ptr().cast(),
                data.len(),
                16,
                1,
                line.as_mut_ptr().cast(),
                line.len(),
                true,
            );
            let expected = b"41 42 43 44 45 46 47 48 49 4a 4b 4c 4d 4e 4f 50  ABCDEFGHIJKLMNOP";
            assert_eq!(ret as usize, expected.len());
            assert_eq!(&line[..expected.len()], expected);
            assert_eq!(line[expected.len()], 0);

            let mut line2 = [0u8; 128];
            let data2 = [1u8, 2, 3, 4, 5, 6, 7, 8];
            let ret = hex_dump_to_buffer(
                data2.as_ptr().cast(),
                data2.len(),
                16,
                4,
                line2.as_mut_ptr().cast(),
                line2.len(),
                false,
            );
            assert_eq!(ret, 17);
            assert_eq!(&line2[..17], b"04030201 08070605");

            let data3 = [1u8, 2, 3, 4];
            let ret = hex_dump_to_buffer(
                data3.as_ptr().cast(),
                data3.len(),
                16,
                2,
                line2.as_mut_ptr().cast(),
                line2.len(),
                false,
            );
            assert_eq!(ret, 9);
            assert_eq!(&line2[..9], b"0201 0403");

            let data4 = b"AB\x01\x7f";
            let ret = hex_dump_to_buffer(
                data4.as_ptr().cast(),
                data4.len(),
                16,
                1,
                line2.as_mut_ptr().cast(),
                line2.len(),
                true,
            );
            assert_eq!(ret, 53);
            assert_eq!(&line2[..11], b"41 42 01 7f");
            assert_eq!(&line2[49..53], b"AB..");
            assert_eq!(line2[53], 0);

            let mut small = [0u8; 8];
            let ret = hex_dump_to_buffer(
                data4.as_ptr().cast(),
                data4.len(),
                16,
                1,
                small.as_mut_ptr().cast(),
                small.len(),
                true,
            );
            assert_eq!(ret, 53);
            assert!(small.iter().any(|&b| b == 0));

            let ret = hex_dump_to_buffer(
                core::ptr::null(),
                4,
                16,
                1,
                core::ptr::null_mut(),
                0,
                true,
            );
            assert_eq!(ret, 53);
        }
    }

    #[test]
    fn print_hex_dump_smoke() {
        unsafe {
            let data = [0x41u8, 0x42, 0x7f];
            print_hex_dump(
                b"\x017\0".as_ptr().cast(),
                b"hexdump: ".as_ptr().cast(),
                bindings::DUMP_PREFIX_OFFSET as c_int,
                16,
                1,
                data.as_ptr().cast(),
                data.len(),
                true,
            );
            print_hex_dump(
                b"\x017\0".as_ptr().cast(),
                b"hexdump: ".as_ptr().cast(),
                bindings::DUMP_PREFIX_ADDRESS as c_int,
                16,
                1,
                data.as_ptr().cast(),
                data.len(),
                false,
            );
            print_hex_dump(
                b"\x017\0".as_ptr().cast(),
                b"hexdump: ".as_ptr().cast(),
                bindings::DUMP_PREFIX_NONE as c_int,
                16,
                1,
                data.as_ptr().cast(),
                data.len(),
                false,
            );
        }
    }
}
