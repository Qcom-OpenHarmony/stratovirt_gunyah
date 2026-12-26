// Copyright (c) 2020 Huawei Technologies Co.,Ltd. All rights reserved.
//
// StratoVirt is licensed under Mulan PSL v2.
// You can use this software according to the terms and conditions of the Mulan
// PSL v2.
// You may obtain a copy of Mulan PSL v2 at:
//         http://license.coscl.org.cn/MulanPSL2
// THIS SOFTWARE IS PROVIDED ON AN "AS IS" BASIS, WITHOUT WARRANTIES OF ANY
// KIND, EITHER EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
// NON-INFRINGEMENT, MERCHANTABILITY OR FIT FOR A PARTICULAR PURPOSE.
// See the Mulan PSL v2 for more details.
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
use std::ptr;

pub type pixman_bool_t = libc::c_int;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct pixman_box16 {
    pub x1: i16,
    pub y1: i16,
    pub x2: i16,
    pub y2: i16,
}
pub type pixman_box16_t = pixman_box16;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct pixman_color {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    pub alpha: u16,
}
pub type pixman_color_t = pixman_color;

#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum pixman_format_code_t {
    PIXMAN_a8r8g8b8 = 537036936,
    PIXMAN_x8r8g8b8 = 537004168,
    PIXMAN_a8b8g8r8 = 537102472,
    PIXMAN_x8b8g8r8 = 537069704,
    PIXMAN_b8g8r8a8 = 537430152,
    PIXMAN_b8g8r8x8 = 537397384,
    PIXMAN_r8g8b8a8 = 537495688,
    PIXMAN_r8g8b8x8 = 537462920,
    PIXMAN_x14r6g6b6 = 537003622,
    PIXMAN_x2r10g10b10 = 537004714,
    PIXMAN_a2r10g10b10 = 537012906,
    PIXMAN_x2b10g10r10 = 537070250,
    PIXMAN_a2b10g10r10 = 537078442,
    PIXMAN_a8r8g8b8_sRGB = 537561224,
    PIXMAN_r8g8b8 = 402786440,
    PIXMAN_b8g8r8 = 402851976,
    PIXMAN_r5g6b5 = 268567909,
    PIXMAN_b5g6r5 = 268633445,
    PIXMAN_a1r5g5b5 = 268571989,
    PIXMAN_x1r5g5b5 = 268567893,
    PIXMAN_a1b5g5r5 = 268637525,
    PIXMAN_x1b5g5r5 = 268633429,
    PIXMAN_a4r4g4b4 = 268584004,
    PIXMAN_x4r4g4b4 = 268567620,
    PIXMAN_a4b4g4r4 = 268649540,
    PIXMAN_x4b4g4r4 = 268633156,
    PIXMAN_a8 = 134316032,
    PIXMAN_r3g3b2 = 134349618,
    PIXMAN_b2g3r3 = 134415154,
    PIXMAN_a2r2g2b2 = 134357538,
    PIXMAN_a2b2g2r2 = 134423074,
    PIXMAN_c8 = 134479872,
    PIXMAN_g8 = 134545408,
    PIXMAN_x4a4 = 134299648,
    PIXMAN_a4 = 67190784,
    PIXMAN_r1g2b1 = 67240225,
    PIXMAN_b1g2r1 = 67305761,
    PIXMAN_a1r1g1b1 = 67244305,
    PIXMAN_a1b1g1r1 = 67309841,
    PIXMAN_c4 = 67371008,
    PIXMAN_g4 = 67436544,
    PIXMAN_a1 = 16846848,
    PIXMAN_g1 = 17104896,
    PIXMAN_yuy2 = 268828672,
    PIXMAN_yv12 = 201785344,
}

#[repr(C)]
#[derive(Default, Debug, Copy, Clone)]
pub struct pixman_image {
    _unused: [u8; 0],
}
pub type pixman_image_t = pixman_image;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct pixman_rectangle16 {
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
}
pub type pixman_rectangle16_t = pixman_rectangle16;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct pixman_region16_data {
    pub size: libc::c_long,
    pub numRects: libc::c_long,
}
pub type pixman_region16_data_t = pixman_region16_data;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct pixman_region16 {
    pub extents: pixman_box16_t,
    pub data: *mut pixman_region16_data_t,
}
pub type pixman_region16_t = pixman_region16;
impl Default for pixman_region16 {
    fn default() -> Self {
        pixman_region16 {
            extents: pixman_box16_t::default(),
            data: ptr::null_mut(),
        }
    }
}

#[repr(u32)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum pixman_op_t {
    PIXMAN_OP_CLEAR = 0,
    PIXMAN_OP_SRC = 1,
    PIXMAN_OP_DST = 2,
    PIXMAN_OP_OVER = 3,
    PIXMAN_OP_OVER_REVERSE = 4,
    PIXMAN_OP_IN = 5,
    PIXMAN_OP_IN_REVERSE = 6,
    PIXMAN_OP_OUT = 7,
    PIXMAN_OP_OUT_REVERSE = 8,
    PIXMAN_OP_ATOP = 9,
    PIXMAN_OP_ATOP_REVERSE = 10,
    PIXMAN_OP_XOR = 11,
    PIXMAN_OP_ADD = 12,
    PIXMAN_OP_SATURATE = 13,
    PIXMAN_OP_DISJOINT_CLEAR = 16,
    PIXMAN_OP_DISJOINT_SRC = 17,
    PIXMAN_OP_DISJOINT_DST = 18,
    PIXMAN_OP_DISJOINT_OVER = 19,
    PIXMAN_OP_DISJOINT_OVER_REVERSE = 20,
    PIXMAN_OP_DISJOINT_IN = 21,
    PIXMAN_OP_DISJOINT_IN_REVERSE = 22,
    PIXMAN_OP_DISJOINT_OUT = 23,
    PIXMAN_OP_DISJOINT_OUT_REVERSE = 24,
    PIXMAN_OP_DISJOINT_ATOP = 25,
    PIXMAN_OP_DISJOINT_ATOP_REVERSE = 26,
    PIXMAN_OP_DISJOINT_XOR = 27,
    PIXMAN_OP_CONJOINT_CLEAR = 32,
    PIXMAN_OP_CONJOINT_SRC = 33,
    PIXMAN_OP_CONJOINT_DST = 34,
    PIXMAN_OP_CONJOINT_OVER = 35,
    PIXMAN_OP_CONJOINT_OVER_REVERSE = 36,
    PIXMAN_OP_CONJOINT_IN = 37,
    PIXMAN_OP_CONJOINT_IN_REVERSE = 38,
    PIXMAN_OP_CONJOINT_OUT = 39,
    PIXMAN_OP_CONJOINT_OUT_REVERSE = 40,
    PIXMAN_OP_CONJOINT_ATOP = 41,
    PIXMAN_OP_CONJOINT_ATOP_REVERSE = 42,
    PIXMAN_OP_CONJOINT_XOR = 43,
    PIXMAN_OP_MULTIPLY = 48,
    PIXMAN_OP_SCREEN = 49,
    PIXMAN_OP_OVERLAY = 50,
    PIXMAN_OP_DARKEN = 51,
    PIXMAN_OP_LIGHTEN = 52,
    PIXMAN_OP_COLOR_DODGE = 53,
    PIXMAN_OP_COLOR_BURN = 54,
    PIXMAN_OP_HARD_LIGHT = 55,
    PIXMAN_OP_SOFT_LIGHT = 56,
    PIXMAN_OP_DIFFERENCE = 57,
    PIXMAN_OP_EXCLUSION = 58,
    PIXMAN_OP_HSL_HUE = 59,
    PIXMAN_OP_HSL_SATURATION = 60,
    PIXMAN_OP_HSL_COLOR = 61,
    PIXMAN_OP_HSL_LUMINOSITY = 62,
}

pub type pixman_image_destroy_func_t =
    Option<unsafe extern "C" fn(image: *mut pixman_image_t, data: *mut libc::c_void)>;

/// # Safety
///
/// Caller should has valid image and data.
pub unsafe extern "C" fn virtio_gpu_unref_resource_callback(
    _image: *mut pixman_image_t,
    data: *mut libc::c_void,
) {
    // The safety of this function is guaranteed by caller.
    pixman_image_unref(data.cast());
}

fn pixman_format_reshift(val: u32, ofs: u32, num: u32) -> u32 {
    ((val >> (ofs)) & ((1 << (num)) - 1)) << ((val >> 22) & 3)
}

pub fn pixman_format_bpp(val: u32) -> u8 {
    pixman_format_reshift(val, 24, 8) as u8
}

pub fn pixman_format_a(val: u32) -> u8 {
    pixman_format_reshift(val, 12, 4) as u8
}

pub fn pixman_format_r(val: u32) -> u8 {
    pixman_format_reshift(val, 8, 4) as u8
}

pub fn pixman_format_g(val: u32) -> u8 {
    pixman_format_reshift(val, 4, 4) as u8
}

pub fn pixman_format_b(val: u32) -> u8 {
    pixman_format_reshift(val, 0, 4) as u8
}

pub fn pixman_format_depth(val: u32) -> u8 {
    pixman_format_a(val)
        .wrapping_add(pixman_format_r(val))
        .wrapping_add(pixman_format_g(val))
        .wrapping_add(pixman_format_b(val))
}

#[cfg(not(target_env = "musl"))]
extern "C" {
    pub fn pixman_format_supported_source(format: pixman_format_code_t) -> pixman_bool_t;
    pub fn pixman_image_composite(
        op: pixman_op_t,
        src: *mut pixman_image_t,
        mask: *mut pixman_image_t,
        dest: *mut pixman_image_t,
        src_x: i16,
        src_y: i16,
        mask_x: i16,
        mask_y: i16,
        dest_x: i16,
        dest_y: i16,
        width: u16,
        height: u16,
    );
    pub fn pixman_image_create_bits(
        format: pixman_format_code_t,
        width: libc::c_int,
        height: libc::c_int,
        bits: *mut u32,
        rowstride_bytes: libc::c_int,
    ) -> *mut pixman_image_t;
    pub fn pixman_image_create_solid_fill(color: *const pixman_color_t) -> *mut pixman_image_t;
    pub fn pixman_image_fill_rectangles(
        op: pixman_op_t,
        image: *mut pixman_image_t,
        color: *const pixman_color_t,
        n_rects: libc::c_int,
        rects: *const pixman_rectangle16_t,
    ) -> pixman_bool_t;
    pub fn pixman_image_get_data(image: *mut pixman_image_t) -> *mut u32;
    pub fn pixman_image_get_format(image: *mut pixman_image_t) -> pixman_format_code_t;
    pub fn pixman_image_get_height(image: *mut pixman_image_t) -> libc::c_int;
    pub fn pixman_image_get_stride(image: *mut pixman_image_t) -> libc::c_int;
    pub fn pixman_image_get_width(image: *mut pixman_image_t) -> libc::c_int;
    pub fn pixman_image_ref(image: *mut pixman_image_t) -> *mut pixman_image_t;
    pub fn pixman_image_set_destroy_function(
        image: *mut pixman_image_t,
        function: pixman_image_destroy_func_t,
        data: *mut libc::c_void,
    );
    pub fn pixman_image_unref(image: *mut pixman_image_t) -> pixman_bool_t;
    pub fn pixman_region_extents(region: *mut pixman_region16_t) -> *mut pixman_box16_t;
    pub fn pixman_region_fini(region: *mut pixman_region16_t);
    pub fn pixman_region_init(region: *mut pixman_region16_t);
    pub fn pixman_region_init_rect(
        region: *mut pixman_region16_t,
        x: libc::c_int,
        y: libc::c_int,
        width: libc::c_uint,
        height: libc::c_uint,
    );
    pub fn pixman_region_intersect(
        new_reg: *mut pixman_region16_t,
        reg1: *mut pixman_region16_t,
        reg2: *mut pixman_region16_t,
    ) -> pixman_bool_t;
    pub fn pixman_region_translate(region: *mut pixman_region16_t, x: libc::c_int, y: libc::c_int);
}

#[cfg(target_env = "musl")]
mod builtin_pixman {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};

    struct BuiltinImage {
        refcount: AtomicI32,
        format: pixman_format_code_t,
        width: i32,
        height: i32,
        stride: i32,
        bits: *mut u32,
        _owned: Option<Vec<u32>>,
        solid: Option<pixman_color_t>,
        destroy_fn: pixman_image_destroy_func_t,
        destroy_data: *mut libc::c_void,
    }

    #[inline]
    fn pack_argb(fmt: pixman_format_code_t, a: u8, r: u8, g: u8, b: u8) -> u32 {
        match fmt {
            pixman_format_code_t::PIXMAN_a8r8g8b8 | pixman_format_code_t::PIXMAN_x8r8g8b8 => {
                ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
            }
            pixman_format_code_t::PIXMAN_a8b8g8r8 | pixman_format_code_t::PIXMAN_x8b8g8r8 => {
                ((a as u32) << 24) | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
            }
            pixman_format_code_t::PIXMAN_b8g8r8a8 | pixman_format_code_t::PIXMAN_b8g8r8x8 => {
                ((b as u32) << 24) | ((g as u32) << 16) | ((r as u32) << 8) | (a as u32)
            }
            pixman_format_code_t::PIXMAN_r8g8b8a8 | pixman_format_code_t::PIXMAN_r8g8b8x8 => {
                ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)
            }
            _ => ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32),
        }
    }

    #[inline]
    fn unpack_argb(fmt: pixman_format_code_t, px: u32) -> (u8, u8, u8, u8) {
        match fmt {
            pixman_format_code_t::PIXMAN_a8r8g8b8 => (
                (px >> 24) as u8,
                (px >> 16) as u8,
                (px >> 8) as u8,
                px as u8,
            ),
            pixman_format_code_t::PIXMAN_x8r8g8b8 => {
                (0xff, (px >> 16) as u8, (px >> 8) as u8, px as u8)
            }
            pixman_format_code_t::PIXMAN_a8b8g8r8 => (
                (px >> 24) as u8,
                px as u8,
                (px >> 8) as u8,
                (px >> 16) as u8,
            ),
            pixman_format_code_t::PIXMAN_x8b8g8r8 => {
                (0xff, px as u8, (px >> 8) as u8, (px >> 16) as u8)
            }
            pixman_format_code_t::PIXMAN_b8g8r8a8 => (
                px as u8,
                (px >> 8) as u8,
                (px >> 16) as u8,
                (px >> 24) as u8,
            ),
            pixman_format_code_t::PIXMAN_b8g8r8x8 => {
                (0xff, (px >> 8) as u8, (px >> 16) as u8, (px >> 24) as u8)
            }
            pixman_format_code_t::PIXMAN_r8g8b8a8 => (
                px as u8,
                (px >> 24) as u8,
                (px >> 16) as u8,
                (px >> 8) as u8,
            ),
            pixman_format_code_t::PIXMAN_r8g8b8x8 => {
                (0xff, (px >> 24) as u8, (px >> 16) as u8, (px >> 8) as u8)
            }
            _ => (0xff, (px >> 16) as u8, (px >> 8) as u8, px as u8),
        }
    }

    pub unsafe fn pixman_format_supported_source(_format: pixman_format_code_t) -> pixman_bool_t {
        1
    }

    pub unsafe fn pixman_image_create_bits(
        format: pixman_format_code_t,
        width: libc::c_int,
        height: libc::c_int,
        bits: *mut u32,
        rowstride_bytes: libc::c_int,
    ) -> *mut pixman_image_t {
        if width <= 0 || height <= 0 {
            return ptr::null_mut();
        }
        let bpp = pixman_format_bpp(format as u32).max(1) as usize;
        let default_stride = ((width as usize * bpp + 31) / 32) * 4;
        let stride = if rowstride_bytes > 0 {
            rowstride_bytes as usize
        } else {
            default_stride
        };
        let (ptr_bits, owned) = if bits.is_null() {
            let total_u32 = (stride * height as usize + 3) / 4;
            let mut v = vec![0u32; total_u32.max(1)];
            let p = v.as_mut_ptr();
            (p, Some(v))
        } else {
            (bits, None)
        };
        let img = Box::new(BuiltinImage {
            refcount: AtomicI32::new(1),
            format,
            width,
            height,
            stride: stride as i32,
            bits: ptr_bits,
            _owned: owned,
            solid: None,
            destroy_fn: None,
            destroy_data: ptr::null_mut(),
        });
        Box::into_raw(img) as *mut pixman_image_t
    }

    pub unsafe fn pixman_image_create_solid_fill(
        color: *const pixman_color_t,
    ) -> *mut pixman_image_t {
        if color.is_null() {
            return ptr::null_mut();
        }
        let img = Box::new(BuiltinImage {
            refcount: AtomicI32::new(1),
            format: pixman_format_code_t::PIXMAN_a8r8g8b8,
            width: 1,
            height: 1,
            stride: 4,
            bits: ptr::null_mut(),
            _owned: None,
            solid: Some(*color),
            destroy_fn: None,
            destroy_data: ptr::null_mut(),
        });
        Box::into_raw(img) as *mut pixman_image_t
    }

    pub unsafe fn pixman_image_ref(image: *mut pixman_image_t) -> *mut pixman_image_t {
        if !image.is_null() {
            let img = &*(image as *const BuiltinImage);
            img.refcount.fetch_add(1, Ordering::Relaxed);
        }
        image
    }

    pub unsafe fn pixman_image_unref(image: *mut pixman_image_t) -> pixman_bool_t {
        if image.is_null() {
            return 1;
        }
        let img = &*(image as *const BuiltinImage);
        if img.refcount.fetch_sub(1, Ordering::AcqRel) == 1 {
            let boxed = Box::from_raw(image as *mut BuiltinImage);
            if let Some(cb) = boxed.destroy_fn {
                cb(image, boxed.destroy_data);
            }
            return 1;
        }
        0
    }

    pub unsafe fn pixman_image_set_destroy_function(
        image: *mut pixman_image_t,
        function: pixman_image_destroy_func_t,
        data: *mut libc::c_void,
    ) {
        if !image.is_null() {
            let img = &mut *(image as *mut BuiltinImage);
            img.destroy_fn = function;
            img.destroy_data = data;
        }
    }

    pub unsafe fn pixman_image_get_data(image: *mut pixman_image_t) -> *mut u32 {
        if image.is_null() {
            return ptr::null_mut();
        }
        (*(image as *const BuiltinImage)).bits
    }

    pub unsafe fn pixman_image_get_format(image: *mut pixman_image_t) -> pixman_format_code_t {
        if image.is_null() {
            return pixman_format_code_t::PIXMAN_x8r8g8b8;
        }
        (*(image as *const BuiltinImage)).format
    }

    pub unsafe fn pixman_image_get_width(image: *mut pixman_image_t) -> libc::c_int {
        if image.is_null() {
            return 0;
        }
        (*(image as *const BuiltinImage)).width
    }

    pub unsafe fn pixman_image_get_height(image: *mut pixman_image_t) -> libc::c_int {
        if image.is_null() {
            return 0;
        }
        (*(image as *const BuiltinImage)).height
    }

    pub unsafe fn pixman_image_get_stride(image: *mut pixman_image_t) -> libc::c_int {
        if image.is_null() {
            return 0;
        }
        (*(image as *const BuiltinImage)).stride
    }

    pub unsafe fn pixman_image_fill_rectangles(
        _op: pixman_op_t,
        image: *mut pixman_image_t,
        color: *const pixman_color_t,
        n_rects: libc::c_int,
        rects: *const pixman_rectangle16_t,
    ) -> pixman_bool_t {
        if image.is_null() || color.is_null() || rects.is_null() || n_rects <= 0 {
            return 1;
        }
        let dst = &*(image as *const BuiltinImage);
        if dst.bits.is_null() || pixman_format_bpp(dst.format as u32) != 32 {
            return 1;
        }
        let c = *color;
        let px = pack_argb(
            dst.format,
            (c.alpha >> 8) as u8,
            (c.red >> 8) as u8,
            (c.green >> 8) as u8,
            (c.blue >> 8) as u8,
        );
        let dst_bytes = dst.bits as *mut u8;
        for i in 0..(n_rects as usize) {
            let r = *rects.add(i);
            let x0 = (r.x as i32).max(0);
            let y0 = (r.y as i32).max(0);
            let x1 = (r.x as i32 + r.width as i32).min(dst.width);
            let y1 = (r.y as i32 + r.height as i32).min(dst.height);
            for y in y0..y1 {
                let row = dst_bytes.offset((y * dst.stride) as isize) as *mut u32;
                for x in x0..x1 {
                    *row.offset(x as isize) = px;
                }
            }
        }
        1
    }

    pub unsafe fn pixman_image_composite(
        op: pixman_op_t,
        src: *mut pixman_image_t,
        mask: *mut pixman_image_t,
        dest: *mut pixman_image_t,
        src_x: i16,
        src_y: i16,
        mask_x: i16,
        mask_y: i16,
        dest_x: i16,
        dest_y: i16,
        width: u16,
        height: u16,
    ) {
        if src.is_null() || dest.is_null() {
            return;
        }
        let s = &*(src as *const BuiltinImage);
        let d = &*(dest as *const BuiltinImage);
        if d.bits.is_null() || pixman_format_bpp(d.format as u32) != 32 {
            return;
        }
        let d_bytes = d.bits as *mut u8;
        let m_opt = if mask.is_null() {
            None
        } else {
            Some(&*(mask as *const BuiltinImage))
        };

        for dy in 0..(height as i32) {
            let ty = dest_y as i32 + dy;
            if ty < 0 || ty >= d.height {
                continue;
            }
            let sy = src_y as i32 + dy;
            if s.solid.is_none() && (sy < 0 || sy >= s.height) {
                continue;
            }
            let d_row = d_bytes.offset((ty * d.stride) as isize) as *mut u32;
            for dx in 0..(width as i32) {
                let tx = dest_x as i32 + dx;
                if tx < 0 || tx >= d.width {
                    continue;
                }
                let (sa, sr, sg, sb) = if let Some(c) = s.solid {
                    (
                        (c.alpha >> 8) as u8,
                        (c.red >> 8) as u8,
                        (c.green >> 8) as u8,
                        (c.blue >> 8) as u8,
                    )
                } else {
                    let sx = src_x as i32 + dx;
                    if sx < 0 || sx >= s.width || s.bits.is_null() {
                        continue;
                    }
                    let s_row = (s.bits as *const u8).offset((sy * s.stride) as isize) as *const u32;
                    unpack_argb(s.format, *s_row.offset(sx as isize))
                };

                let ma = if let Some(m) = m_opt {
                    let mx = mask_x as i32 + dx;
                    let my = mask_y as i32 + dy;
                    if mx < 0 || mx >= m.width || my < 0 || my >= m.height || m.bits.is_null() {
                        0u8
                    } else if m.format == pixman_format_code_t::PIXMAN_a8 {
                        *((m.bits as *const u8).offset((my * m.stride + mx) as isize))
                    } else {
                        255u8
                    }
                } else {
                    255u8
                };

                if matches!(op, pixman_op_t::PIXMAN_OP_SRC) && m_opt.is_none() {
                    *d_row.offset(tx as isize) = pack_argb(d.format, sa, sr, sg, sb);
                } else if ma == 255 && sa == 255 {
                    *d_row.offset(tx as isize) = pack_argb(d.format, 255, sr, sg, sb);
                } else if ma > 0 {
                    let alpha = ((sa as u32) * (ma as u32)) / 255;
                    let inv = 255 - alpha;
                    let (_, dr, dg, db) = unpack_argb(d.format, *d_row.offset(tx as isize));
                    let or = ((sr as u32 * alpha + dr as u32 * inv) / 255) as u8;
                    let og = ((sg as u32 * alpha + dg as u32 * inv) / 255) as u8;
                    let ob = ((sb as u32 * alpha + db as u32 * inv) / 255) as u8;
                    *d_row.offset(tx as isize) = pack_argb(d.format, 255, or, og, ob);
                }
            }
        }
    }

    pub unsafe fn pixman_region_init(region: *mut pixman_region16_t) {
        if !region.is_null() {
            *region = pixman_region16_t::default();
        }
    }

    pub unsafe fn pixman_region_init_rect(
        region: *mut pixman_region16_t,
        x: libc::c_int,
        y: libc::c_int,
        width: libc::c_uint,
        height: libc::c_uint,
    ) {
        if !region.is_null() {
            (*region).extents = pixman_box16_t {
                x1: x as i16,
                y1: y as i16,
                x2: (x + width as i32) as i16,
                y2: (y + height as i32) as i16,
            };
            (*region).data = ptr::null_mut();
        }
    }

    pub unsafe fn pixman_region_fini(region: *mut pixman_region16_t) {
        if !region.is_null() {
            (*region).data = ptr::null_mut();
        }
    }

    pub unsafe fn pixman_region_extents(region: *mut pixman_region16_t) -> *mut pixman_box16_t {
        if region.is_null() {
            return ptr::null_mut();
        }
        &mut (*region).extents
    }

    pub unsafe fn pixman_region_intersect(
        new_reg: *mut pixman_region16_t,
        reg1: *mut pixman_region16_t,
        reg2: *mut pixman_region16_t,
    ) -> pixman_bool_t {
        if new_reg.is_null() || reg1.is_null() || reg2.is_null() {
            return 0;
        }
        let b1 = (*reg1).extents;
        let b2 = (*reg2).extents;
        let x1 = b1.x1.max(b2.x1);
        let y1 = b1.y1.max(b2.y1);
        let x2 = b1.x2.min(b2.x2);
        let y2 = b1.y2.min(b2.y2);
        if x1 < x2 && y1 < y2 {
            (*new_reg).extents = pixman_box16_t { x1, y1, x2, y2 };
            1
        } else {
            (*new_reg).extents = pixman_box16_t::default();
            1
        }
    }

    pub unsafe fn pixman_region_translate(
        region: *mut pixman_region16_t,
        x: libc::c_int,
        y: libc::c_int,
    ) {
        if !region.is_null() {
            let e = &mut (*region).extents;
            e.x1 = e.x1.saturating_add(x as i16);
            e.x2 = e.x2.saturating_add(x as i16);
            e.y1 = e.y1.saturating_add(y as i16);
            e.y2 = e.y2.saturating_add(y as i16);
        }
    }
}

#[cfg(target_env = "musl")]
pub use builtin_pixman::*;
