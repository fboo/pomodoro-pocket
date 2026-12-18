//! The countdown's digits, drawn from the mocks' own typeface.
//!
//! The interface's font system draws from a small set of fixed pixel sizes, the
//! largest being 52, and any bigger request is that bitmap stretched up — a
//! 68 px countdown would come out soft. Space Grotesk is loaded here at the
//! exact pixel size the window needs, so the digits stay sharp at every window
//! size, and match the mocks, which set the clock in the same face.

use raylib_sys::{self as ffi, Color, Vector2};
use rayui::paint::Painter;
use std::ffi::CString;
use std::sync::Mutex;

/// Space Grotesk, under the SIL Open Font License (see fonts/).
static FONT_BYTES: &[u8] = include_bytes!("../fonts/SpaceGrotesk.ttf");

struct Atlas {
    font: ffi::Font,
    px: i32,
}

// The atlases belong to the thread that draws; the lock only guards the list.
unsafe impl Send for Atlas {}

/// One atlas per pixel size in use. A frame draws the countdown and the hour at
/// two sizes, and the textures stay alive until the program ends: a texture
/// freed while the frame's draw list still refers to it would paint garbage.
static ATLASES: Mutex<Vec<Atlas>> = Mutex::new(Vec::new());

/// Where the ink of a drawn line starts, as a fraction of the size: the face's
/// glyphs sit a little in from their box, measured once against raylib's own.
const INK_X: f32 = 0.044;
const INK_Y: f32 = 0.19;

/// The face's digits stand this tall, as a fraction of their size.
const DIGIT_HEIGHT: f32 = 0.573;

/// Runs `f` with the atlas built at `px` pixels per glyph, building it the first
/// time that size is asked for — the countdown, the hour, or a resized window.
fn with_atlas<R>(px: i32, f: impl FnOnce(&ffi::Font) -> R) -> Option<R> {
    let mut atlases = ATLASES.lock().ok()?;
    let index = match atlases.iter().position(|atlas| atlas.px == px) {
        Some(index) => index,
        None => {
            let mut codes: Vec<i32> = (32..127).collect();
            let font = unsafe {
                ffi::LoadFontFromMemory(
                    b".ttf\0".as_ptr() as *const std::os::raw::c_char,
                    FONT_BYTES.as_ptr(),
                    FONT_BYTES.len() as i32,
                    px,
                    codes.as_mut_ptr(),
                    codes.len() as i32,
                )
            };
            if font.texture.id == 0 {
                return None;
            }
            unsafe {
                ffi::SetTextureFilter(
                    font.texture,
                    ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32,
                )
            };
            atlases.push(Atlas { font, px });
            atlases.len() - 1
        }
    };
    Some(f(&atlases[index].font))
}

/// The atlas size and the physical scale a logical size lands on.
fn pixels(p: &Painter, size: f32) -> (i32, f32) {
    let scale = p.scale;
    let px = (size * scale * p.dpi).round().max(1.0) as i32;
    (px, scale)
}

fn measure(font: &ffi::Font, text: &CString, px: i32, spacing: f32) -> f32 {
    unsafe { ffi::MeasureTextEx(*font, text.as_ptr(), px as f32, spacing * px as f32).x }
}

/// How wide `text` is, in logical units, at `size`; `spacing` is a fraction of
/// the size, negative to tighten.
pub fn width(p: &Painter, text: &str, size: f32, spacing: f32) -> f32 {
    let (px, scale) = pixels(p, size);
    let Ok(text) = CString::new(text) else { return 0.0 };
    with_atlas(px, |font| measure(font, &text, px, spacing)).map_or(0.0, |w| w / scale)
}

/// Draws `text` with its ink starting at (`x`, `y`), in logical units.
pub fn draw(p: &Painter, text: &str, x: f32, y: f32, size: f32, spacing: f32, c: Color) -> f32 {
    let (px, scale) = pixels(p, size);
    let Ok(text) = CString::new(text) else { return 0.0 };
    let at_x = (x - INK_X * size + p.origin.0) * scale;
    let at_y = (y - INK_Y * size + p.origin.1) * scale;
    with_atlas(px, |font| unsafe {
        ffi::DrawTextEx(
            *font,
            text.as_ptr(),
            Vector2 { x: at_x, y: at_y },
            px as f32,
            spacing * px as f32,
            c,
        );
        measure(font, &text, px, spacing) / scale
    })
    .unwrap_or(0.0)
}

/// Draws `text` with its ink ending at `right` and its middle on `cy`.
pub fn draw_right(
    p: &Painter,
    text: &str,
    right: f32,
    cy: f32,
    size: f32,
    spacing: f32,
    c: Color,
) -> f32 {
    let w = width(p, text, size, spacing);
    draw(
        p,
        text,
        right - w,
        cy - size * DIGIT_HEIGHT * 0.5,
        size,
        spacing,
        c,
    );
    w
}
