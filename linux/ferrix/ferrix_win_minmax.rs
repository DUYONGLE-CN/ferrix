// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of `lib/win_minmax.c`.
//!
//! Selected with `CONFIG_FERRIX_RUST_WIN_MINMAX`.

use kernel::prelude::*;

#[derive(Copy, Clone)]
#[repr(C)]
struct MinmaxSample {
    t: u32,
    v: u32,
}

/// Windowed min/max tracker state matching `struct minmax`.
#[repr(C)]
pub struct Minmax {
    s: [MinmaxSample; 3],
}

#[inline]
fn minmax_reset_state(m: *mut Minmax, t: u32, meas: u32) -> u32 {
    let val = MinmaxSample { t, v: meas };
    unsafe {
        (*m).s[0] = val;
        (*m).s[1] = val;
        (*m).s[2] = val;
    }
    meas
}

#[inline]
unsafe fn subwin_update(m: *mut Minmax, win: u32, val: MinmaxSample) -> u32 {
    unsafe {
        let dt = val.t.wrapping_sub((*m).s[0].t);

        if dt > win {
            (*m).s[0] = (*m).s[1];
            (*m).s[1] = (*m).s[2];
            (*m).s[2] = val;
            if val.t.wrapping_sub((*m).s[0].t) > win {
                (*m).s[0] = (*m).s[1];
                (*m).s[1] = (*m).s[2];
                (*m).s[2] = val;
            }
        } else if (*m).s[1].t == (*m).s[0].t && dt > win / 4 {
            (*m).s[2] = val;
            (*m).s[1] = val;
        } else if (*m).s[2].t == (*m).s[1].t && dt > win / 2 {
            (*m).s[2] = val;
        }
        (*m).s[0].v
    }
}

/// Update the tracker with a new maximum measurement.
#[no_mangle]
pub extern "C" fn minmax_running_max(m: *mut Minmax, win: u32, t: u32, meas: u32) -> u32 {
    unsafe {
        let val = MinmaxSample { t, v: meas };

        if val.v >= (*m).s[0].v || val.t.wrapping_sub((*m).s[2].t) > win {
            return minmax_reset_state(m, t, meas);
        }

        if val.v >= (*m).s[1].v {
            (*m).s[2] = val;
            (*m).s[1] = val;
        } else if val.v >= (*m).s[2].v {
            (*m).s[2] = val;
        }

        subwin_update(m, win, val)
    }
}

/// Update the tracker with a new minimum measurement.
#[no_mangle]
pub extern "C" fn minmax_running_min(m: *mut Minmax, win: u32, t: u32, meas: u32) -> u32 {
    unsafe {
        let val = MinmaxSample { t, v: meas };

        if val.v <= (*m).s[0].v || val.t.wrapping_sub((*m).s[2].t) > win {
            return minmax_reset_state(m, t, meas);
        }

        if val.v <= (*m).s[1].v {
            (*m).s[2] = val;
            (*m).s[1] = val;
        } else if val.v <= (*m).s[2].v {
            (*m).s[2] = val;
        }

        subwin_update(m, win, val)
    }
}

#[kunit_tests(ferrix_win_minmax)]
mod tests {
    #![allow(unused_unsafe)]

    use super::*;

    fn new_minmax() -> Minmax {
        Minmax {
            s: [MinmaxSample { t: 0, v: 0 }; 3],
        }
    }

    #[test]
    fn minmax_running_max_sequence() {
        unsafe {
            let mut m = new_minmax();
            let seq = [
                (1u32, 50u32),
                (10, 40),
                (20, 55),
                (30, 60),
                (40, 45),
                (70, 58),
                (90, 52),
                (120, 48),
                (131, 47),
                (160, 56),
            ];
            let expected = [50u32, 50, 55, 60, 60, 60, 60, 60, 58, 58];
            for (i, &(t, v)) in seq.iter().enumerate() {
                assert_eq!(minmax_running_max(&mut m, 100, t, v), expected[i]);
            }
            assert_eq!(m.s[0].t, 70);
            assert_eq!(m.s[0].v, 58);
            assert_eq!(m.s[1].t, 160);
            assert_eq!(m.s[1].v, 56);
            assert_eq!(m.s[2].t, 160);
            assert_eq!(m.s[2].v, 56);

            let mut r = new_minmax();
            let reset_seq = [(0u32, 5u32), (2, 3), (20, 7), (21, 8)];
            let reset_expected = [5u32, 5, 7, 8];
            for (i, &(t, v)) in reset_seq.iter().enumerate() {
                assert_eq!(minmax_running_max(&mut r, 10, t, v), reset_expected[i]);
            }
        }
    }

    #[test]
    fn minmax_running_min_sequence() {
        unsafe {
            let mut m = Minmax {
                s: [MinmaxSample { t: 1, v: 1000 }; 3],
            };
            let seq = [
                (2u32, 500u32),
                (15, 450),
                (30, 600),
                (40, 550),
                (42, 400),
                (80, 480),
                (100, 520),
                (180, 530),
                (181, 420),
            ];
            let expected = [500u32, 450, 450, 450, 400, 400, 400, 480, 420];
            for (i, &(t, v)) in seq.iter().enumerate() {
                assert_eq!(minmax_running_min(&mut m, 100, t, v), expected[i]);
            }
            assert_eq!(m.s[0].t, 181);
            assert_eq!(m.s[0].v, 420);
            assert_eq!(m.s[1].t, 181);
            assert_eq!(m.s[2].t, 181);

            let mut r = Minmax {
                s: [MinmaxSample { t: 1, v: 1000 }; 3],
            };
            let reset_seq = [(2u32, 500u32), (12, 600), (13, 700)];
            let reset_expected = [500u32, 500, 600];
            for (i, &(t, v)) in reset_seq.iter().enumerate() {
                assert_eq!(minmax_running_min(&mut r, 10, t, v), reset_expected[i]);
            }
        }
    }
}
