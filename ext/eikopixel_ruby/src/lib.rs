//! Ruby bindings for `eikopixel`: the Eikogram Pixel Model — the format-free
//! raster surface and its projection vocabulary.
//!
//! A [`Surface`] is a decoded, format-free pixel surface. Format models
//! project to and from it through the crate's `ToSurface` / `FromSurface`
//! traits; `ToNativeSurface` / `ToAnimation` project native channel layouts
//! and multi-frame framing. The vocabulary here contains no concrete image
//! format.
//!
//! The Ruby surface is the `Eikopixel` module:
//!
//! ```ruby
//! require "eikopixel"
//!
//! surface = Eikopixel::Surface.from_rgba8(2, 1, "\x07\x00\x00\xff\x07\x00\x00\xff".b)
//! surface.width        # => 2
//! surface.height       # => 1
//! surface.stride       # => 8
//! surface.pixels       # => the row-major pixel bytes (ASCII-8BIT)
//! surface.color_type   # => :rgba8
//! surface.color_space  # => :srgb
//! surface.palette      # => []
//! surface.rgba8_pixels # => the tightly packed RGBA-8 bytes
//! ```
//!
//! `ColorType` and `ColorSpace` name the enum variants as Symbols, exposed as
//! constants (`Eikopixel::ColorType::RGBA8`, `Eikopixel::ColorSpace::SRGB`, ...).
//! `DisposeOp` and `BlendOp` do the same for frame framing. `FrameDelay`,
//! `Frame` and `Animation` carry multi-frame framing; `IccProfile` carries an
//! embedded colour profile; `LossEntry` is one recorded loss of a
//! `LossReport`.
//!
//! A surface that cannot be built, or whose pixels cannot be read as the
//! requested colour type, raises `Eikopixel::LossError` carrying the
//! `Eikopixel::LossReport`; malformed argument values raise `TypeError` /
//! `ArgumentError` in the usual Ruby way.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use eikopixel::{
    Animation as CoreAnimation, BlendOp as CoreBlendOp, ColorSpace as CoreColorSpace,
    ColorType as CoreColorType, DisposeOp as CoreDisposeOp, Frame as CoreFrame,
    FrameDelay as CoreFrameDelay, IccProfile as CoreIccProfile, LoopCount as CoreLoopCount,
    LossReport as CoreLossReport, PaletteEntry as CorePaletteEntry, Surface as CoreSurface,
};
use magnus::{
    function, method,
    prelude::*,
    scan_args::{get_kwargs, scan_args},
    typed_data::Obj,
    Error, ExceptionClass, Integer, RArray, RHash, RString, Ruby, Symbol, Value,
};

// ---------------------------------------------------------------------------
// Error helpers
// ---------------------------------------------------------------------------

/// The `Eikopixel::LossError` class, or `StandardError` if someone removed
/// the constant.
fn loss_error_class(ruby: &Ruby) -> ExceptionClass {
    ruby.define_module("Eikopixel")
        .and_then(|module| module.const_get::<_, ExceptionClass>("LossError"))
        .unwrap_or_else(|_| ruby.exception_standard_error())
}

/// A `LossReport` raised as `Eikopixel::LossError`, carrying the report.
fn loss_error(ruby: &Ruby, report: CoreLossReport) -> Error {
    let message = report.to_string();
    let class = loss_error_class(ruby);
    let report_object = ruby.obj_wrap(LossReport::from_core(report));
    match class.new_instance((ruby.str_new(&message), report_object)) {
        Ok(exception) => Error::from(exception),
        Err(error) => error,
    }
}

fn type_error(ruby: &Ruby, message: impl Into<Cow<'static, str>>) -> Error {
    Error::new(ruby.exception_type_error(), message)
}

fn arg_error(ruby: &Ruby, message: impl Into<Cow<'static, str>>) -> Error {
    Error::new(ruby.exception_arg_error(), message)
}

// ---------------------------------------------------------------------------
// Argument coercion
// ---------------------------------------------------------------------------

/// A String or Symbol, as a Ruby UTF-8 String.
fn coerce_string(ruby: &Ruby, value: Value, name: &str) -> Result<String, Error> {
    if let Some(s) = RString::from_value(value) {
        return s.to_string();
    }
    if let Some(sym) = Symbol::from_value(value) {
        return Ok(sym.name()?.into_owned());
    }
    Err(type_error(
        ruby,
        format!("{name} must be a String or Symbol"),
    ))
}

/// `None` for an omitted or `nil` keyword value.
fn non_nil(value: Option<Value>) -> Option<Value> {
    value.filter(|v| !v.is_nil())
}

fn integer_arg(ruby: &Ruby, value: Value, name: &str) -> Result<Integer, Error> {
    // `Integer::try_convert` would also truncate Floats through `to_int`;
    // a pixel coordinate or channel must be an actual Integer.
    Integer::from_value(value).ok_or_else(|| type_error(ruby, format!("{name} must be an Integer")))
}

fn u8_arg(ruby: &Ruby, value: Value, name: &str) -> Result<u8, Error> {
    let n = integer_arg(ruby, value, name)?.to_i64()?;
    u8::try_from(n).map_err(|_| arg_error(ruby, format!("{name} must be an Integer in 0..255")))
}

fn u32_arg(ruby: &Ruby, value: Value, name: &str) -> Result<u32, Error> {
    let n = integer_arg(ruby, value, name)?.to_i64()?;
    u32::try_from(n)
        .map_err(|_| arg_error(ruby, format!("{name} must be an Integer in 0..4294967295")))
}

fn usize_arg(ruby: &Ruby, value: Value, name: &str) -> Result<usize, Error> {
    let n = integer_arg(ruby, value, name)?.to_i64()?;
    usize::try_from(n)
        .map_err(|_| arg_error(ruby, format!("{name} must be a non-negative Integer")))
}

/// The raw bytes of a String (copied immediately) or an Array of Integers
/// in 0..255.
fn byte_content(ruby: &Ruby, value: Value, name: &str) -> Result<Vec<u8>, Error> {
    if let Some(string) = RString::from_value(value) {
        // Copy the bytes; no Ruby call happens while the slice is borrowed.
        return Ok(unsafe { string.as_slice().to_vec() });
    }
    if let Some(array) = RArray::from_value(value) {
        let mut bytes = Vec::with_capacity(array.len());
        for index in 0..array.len() {
            let item: Value = array.entry(index as isize)?;
            let number = integer_arg(ruby, item, name)?.to_i64()?;
            let byte = u8::try_from(number)
                .map_err(|_| arg_error(ruby, format!("{name} must contain Integers in 0..255")))?;
            bytes.push(byte);
        }
        return Ok(bytes);
    }
    Err(type_error(
        ruby,
        format!("{name} must be a String or an Array of byte Integers"),
    ))
}

/// A String or Symbol reduced to its lower-case letters and digits, so that
/// `:gray_alpha8`, `"gray_alpha8"`, `"gray+alpha-16"` and `"GrayAlpha8"` all
/// name the same variant.
fn normalized_name(text: &str) -> String {
    text.chars()
        .filter(|character| *character != '_' && *character != '-' && *character != '+')
        .flat_map(char::to_lowercase)
        .collect()
}

// ---------------------------------------------------------------------------
// ColorType — pixel layout names and geometry helpers
// ---------------------------------------------------------------------------

const COLOR_TYPES: [CoreColorType; 10] = [
    CoreColorType::Rgba8,
    CoreColorType::Rgb8,
    CoreColorType::Indexed8,
    CoreColorType::Gray8,
    CoreColorType::GrayAlpha8,
    CoreColorType::Rgba16,
    CoreColorType::Rgb16,
    CoreColorType::Gray16,
    CoreColorType::GrayAlpha16,
    CoreColorType::Cmyk8,
];

fn color_type_name(color_type: CoreColorType) -> &'static str {
    match color_type {
        CoreColorType::Rgba8 => "rgba8",
        CoreColorType::Rgb8 => "rgb8",
        CoreColorType::Indexed8 => "indexed8",
        CoreColorType::Gray8 => "gray8",
        CoreColorType::GrayAlpha8 => "gray_alpha8",
        CoreColorType::Rgba16 => "rgba16",
        CoreColorType::Rgb16 => "rgb16",
        CoreColorType::Gray16 => "gray16",
        CoreColorType::GrayAlpha16 => "gray_alpha16",
        CoreColorType::Cmyk8 => "cmyk8",
    }
}

fn color_type_code(color_type: CoreColorType) -> u8 {
    match color_type {
        CoreColorType::Rgba8 => 1,
        CoreColorType::Rgb8 => 2,
        CoreColorType::Indexed8 => 3,
        CoreColorType::Gray8 => 4,
        CoreColorType::GrayAlpha8 => 5,
        CoreColorType::Rgba16 => 6,
        CoreColorType::Rgb16 => 7,
        CoreColorType::Gray16 => 8,
        CoreColorType::GrayAlpha16 => 9,
        CoreColorType::Cmyk8 => 10,
    }
}

fn parse_color_type(ruby: &Ruby, value: Value, name: &str) -> Result<CoreColorType, Error> {
    let text = coerce_string(ruby, value, name)?;
    match normalized_name(&text).as_str() {
        "rgba8" => Ok(CoreColorType::Rgba8),
        "rgb8" => Ok(CoreColorType::Rgb8),
        "indexed8" => Ok(CoreColorType::Indexed8),
        "gray8" => Ok(CoreColorType::Gray8),
        "grayalpha8" => Ok(CoreColorType::GrayAlpha8),
        "rgba16" => Ok(CoreColorType::Rgba16),
        "rgb16" => Ok(CoreColorType::Rgb16),
        "gray16" => Ok(CoreColorType::Gray16),
        "grayalpha16" => Ok(CoreColorType::GrayAlpha16),
        "cmyk8" => Ok(CoreColorType::Cmyk8),
        _ => Err(arg_error(
            ruby,
            format!(
                "unknown {name} {text:?} (expected :rgba8, :rgb8, :indexed8, :gray8, \
                 :gray_alpha8, :rgba16, :rgb16, :gray16, :gray_alpha16 or :cmyk8)"
            ),
        )),
    }
}

fn color_type_bytes_per_pixel(ruby: &Ruby, value: Value) -> Result<usize, Error> {
    Ok(parse_color_type(ruby, value, "color_type")?.bytes_per_pixel())
}

fn color_type_channels(ruby: &Ruby, value: Value) -> Result<usize, Error> {
    Ok(parse_color_type(ruby, value, "color_type")?.channels())
}

fn color_type_channel_bits(ruby: &Ruby, value: Value) -> Result<u8, Error> {
    Ok(parse_color_type(ruby, value, "color_type")?.channel_bits())
}

fn color_type_is_indexed(ruby: &Ruby, value: Value) -> Result<bool, Error> {
    Ok(parse_color_type(ruby, value, "color_type")?.is_indexed())
}

fn color_type_label(ruby: &Ruby, value: Value) -> Result<String, Error> {
    Ok(parse_color_type(ruby, value, "color_type")?
        .label()
        .to_string())
}

// ---------------------------------------------------------------------------
// ColorSpace — colour semantics names
// ---------------------------------------------------------------------------

const COLOR_SPACES: [CoreColorSpace; 4] = [
    CoreColorSpace::Srgb,
    CoreColorSpace::Gray,
    CoreColorSpace::Cmyk,
    CoreColorSpace::Unspecified,
];

fn color_space_name(color_space: CoreColorSpace) -> &'static str {
    match color_space {
        CoreColorSpace::Srgb => "srgb",
        CoreColorSpace::Gray => "gray",
        CoreColorSpace::Cmyk => "cmyk",
        CoreColorSpace::Unspecified => "unspecified",
    }
}

fn color_space_code(color_space: CoreColorSpace) -> u8 {
    match color_space {
        CoreColorSpace::Srgb => 1,
        CoreColorSpace::Gray => 2,
        CoreColorSpace::Cmyk => 3,
        CoreColorSpace::Unspecified => 4,
    }
}

fn parse_color_space(ruby: &Ruby, value: Value, name: &str) -> Result<CoreColorSpace, Error> {
    let text = coerce_string(ruby, value, name)?;
    match normalized_name(&text).as_str() {
        "srgb" => Ok(CoreColorSpace::Srgb),
        "gray" => Ok(CoreColorSpace::Gray),
        "cmyk" => Ok(CoreColorSpace::Cmyk),
        "unspecified" => Ok(CoreColorSpace::Unspecified),
        _ => Err(arg_error(
            ruby,
            format!(
                "unknown {name} {text:?} \
                 (expected :srgb, :gray, :cmyk or :unspecified)"
            ),
        )),
    }
}

// ---------------------------------------------------------------------------
// DisposeOp / BlendOp — multi-frame framing names
// ---------------------------------------------------------------------------

const DISPOSE_OPS: [CoreDisposeOp; 3] = [
    CoreDisposeOp::Keep,
    CoreDisposeOp::Background,
    CoreDisposeOp::Previous,
];

fn dispose_op_name(dispose: CoreDisposeOp) -> &'static str {
    match dispose {
        CoreDisposeOp::Keep => "keep",
        CoreDisposeOp::Background => "background",
        CoreDisposeOp::Previous => "previous",
    }
}

fn dispose_op_code(dispose: CoreDisposeOp) -> u8 {
    match dispose {
        CoreDisposeOp::Keep => 1,
        CoreDisposeOp::Background => 2,
        CoreDisposeOp::Previous => 3,
    }
}

fn parse_dispose_op(ruby: &Ruby, value: Value, name: &str) -> Result<CoreDisposeOp, Error> {
    let text = coerce_string(ruby, value, name)?;
    match normalized_name(&text).as_str() {
        "keep" => Ok(CoreDisposeOp::Keep),
        "background" => Ok(CoreDisposeOp::Background),
        "previous" => Ok(CoreDisposeOp::Previous),
        _ => Err(arg_error(
            ruby,
            format!(
                "unknown dispose operation {text:?} \
                 (expected :keep, :background or :previous)"
            ),
        )),
    }
}

const BLEND_OPS: [CoreBlendOp; 2] = [CoreBlendOp::Source, CoreBlendOp::Over];

fn blend_op_name(blend: CoreBlendOp) -> &'static str {
    match blend {
        CoreBlendOp::Source => "source",
        CoreBlendOp::Over => "over",
    }
}

fn blend_op_code(blend: CoreBlendOp) -> u8 {
    match blend {
        CoreBlendOp::Source => 1,
        CoreBlendOp::Over => 2,
    }
}

fn parse_blend_op(ruby: &Ruby, value: Value, name: &str) -> Result<CoreBlendOp, Error> {
    let text = coerce_string(ruby, value, name)?;
    match normalized_name(&text).as_str() {
        "source" => Ok(CoreBlendOp::Source),
        "over" => Ok(CoreBlendOp::Over),
        _ => Err(arg_error(
            ruby,
            format!("unknown blend operation {text:?} (expected :source or :over)"),
        )),
    }
}

/// An Array of `Eikopixel::PaletteEntry`.
fn parse_palette(ruby: &Ruby, value: Value) -> Result<Vec<CorePaletteEntry>, Error> {
    let array = RArray::from_value(value)
        .ok_or_else(|| type_error(ruby, "palette must be an Array of Eikopixel::PaletteEntry"))?;
    let mut palette = Vec::with_capacity(array.len());
    for index in 0..array.len() {
        let item: Value = array.entry(index as isize)?;
        let entry = Obj::<PaletteEntry>::try_convert(item).map_err(|_| {
            type_error(
                ruby,
                format!("palette[{index}] must be a Eikopixel::PaletteEntry"),
            )
        })?;
        palette.push(entry.inner);
    }
    Ok(palette)
}

fn icc_profile_arg(ruby: &Ruby, value: Value, name: &str) -> Result<CoreIccProfile, Error> {
    Obj::<IccProfile>::try_convert(value)
        .map(|profile| profile.inner.clone())
        .map_err(|_| type_error(ruby, format!("{name} must be a Eikopixel::IccProfile")))
}

fn surface_arg(ruby: &Ruby, value: Value, name: &str) -> Result<CoreSurface, Error> {
    Obj::<Surface>::try_convert(value)
        .map(|surface| surface.inner.clone())
        .map_err(|_| type_error(ruby, format!("{name} must be a Eikopixel::Surface")))
}

fn frame_arg(ruby: &Ruby, value: Value, name: &str) -> Result<CoreFrame, Error> {
    Obj::<Frame>::try_convert(value)
        .map(|frame| frame.inner.clone())
        .map_err(|_| type_error(ruby, format!("{name} must be a Eikopixel::Frame")))
}

fn frame_delay_arg(ruby: &Ruby, value: Value, name: &str) -> Result<CoreFrameDelay, Error> {
    Obj::<FrameDelay>::try_convert(value)
        .map(|delay| delay.inner)
        .map_err(|_| type_error(ruby, format!("{name} must be a Eikopixel::FrameDelay")))
}

fn loop_count_arg(ruby: &Ruby, value: Value, name: &str) -> Result<CoreLoopCount, Error> {
    Obj::<LoopCount>::try_convert(value)
        .map(|loop_count| loop_count.inner)
        .map_err(|_| type_error(ruby, format!("{name} must be a Eikopixel::LoopCount")))
}

// ---------------------------------------------------------------------------
// IccProfile — an embedded colour profile
// ---------------------------------------------------------------------------

/// An embedded ICC colour profile: raw profile bytes and an optional carried
/// name.
#[magnus::wrap(
    class = "Eikopixel::IccProfile",
    free_immediately,
    size,
    frozen_shareable
)]
#[derive(Clone)]
struct IccProfile {
    inner: CoreIccProfile,
}

fn icc_profile_inspect(profile: &CoreIccProfile) -> String {
    match &profile.name {
        Some(name) => format!(
            "#<Eikopixel::IccProfile name={:?} data={} bytes>",
            name,
            profile.data.len()
        ),
        None => format!("#<Eikopixel::IccProfile data={} bytes>", profile.data.len()),
    }
}

fn push_icc_profile_hash(parts: &mut Vec<u8>, profile: &Option<CoreIccProfile>) {
    match profile {
        Some(profile) => {
            parts.push(1);
            parts.extend_from_slice(&(profile.data.len() as u64).to_le_bytes());
            parts.extend_from_slice(&profile.data);
            match &profile.name {
                Some(name) => {
                    parts.push(1);
                    parts.extend_from_slice(&(name.len() as u64).to_le_bytes());
                    parts.extend_from_slice(name.as_bytes());
                }
                None => parts.push(0),
            }
        }
        None => parts.push(0),
    }
}

impl IccProfile {
    /// `Eikopixel::IccProfile.new(data, name = nil) -> Eikopixel::IccProfile`
    ///
    /// Raw ICC profile bytes (starting with the 128-byte profile header) and
    /// an optional carried name.
    fn new(ruby: &Ruby, args: &[Value]) -> Result<IccProfile, Error> {
        let args = scan_args::<(Value,), (Option<Value>,), (), (), (), ()>(args)?;
        let (data_value,) = args.required;
        let (name_value,) = args.optional;
        let data = byte_content(ruby, data_value, "data")?;
        let name = match non_nil(name_value) {
            Some(value) => Some(coerce_string(ruby, value, "name")?),
            None => None,
        };
        Ok(IccProfile {
            inner: CoreIccProfile { data, name },
        })
    }

    /// `Eikopixel::IccProfile.named(name, data) -> Eikopixel::IccProfile`
    /// — a profile with a carried name.
    fn named(ruby: &Ruby, name_value: Value, data_value: Value) -> Result<IccProfile, Error> {
        let name = coerce_string(ruby, name_value, "name")?;
        let data = byte_content(ruby, data_value, "data")?;
        Ok(IccProfile {
            inner: CoreIccProfile::named(name, data),
        })
    }

    /// The raw ICC profile bytes (ASCII-8BIT).
    fn data(ruby: &Ruby, rb_self: &IccProfile) -> RString {
        ruby.str_from_slice(&rb_self.inner.data)
    }

    /// The carried profile name, or `nil`.
    fn name(&self) -> Option<String> {
        self.inner.name.clone()
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<IccProfile>::try_convert(other)
            .map(|other| other.inner == self.inner)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.inner.data.hash(&mut hasher);
        self.inner.name.hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        icc_profile_inspect(&self.inner)
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::Surface — the format-free raster surface
// ---------------------------------------------------------------------------

/// A decoded, format-free pixel surface: the pixel layout, colour space,
/// palette, embedded ICC profile and row-major pixel buffer of a raster
/// image.
#[magnus::wrap(class = "Eikopixel::Surface", free_immediately, size, frozen_shareable)]
struct Surface {
    inner: CoreSurface,
}

/// Parse `(width, height, pixels)` for the tightly packed constructors.
fn packed_args(ruby: &Ruby, args: &[Value]) -> Result<(u32, u32, Vec<u8>), Error> {
    let args = scan_args::<(Value, Value, Value), (), (), (), (), ()>(args)?;
    let (width_value, height_value, pixels_value) = args.required;
    Ok((
        u32_arg(ruby, width_value, "width")?,
        u32_arg(ruby, height_value, "height")?,
        byte_content(ruby, pixels_value, "pixels")?,
    ))
}

fn surface_from_result(
    ruby: &Ruby,
    result: Result<CoreSurface, CoreLossReport>,
) -> Result<Surface, Error> {
    match result {
        Ok(inner) => Ok(Surface { inner }),
        Err(report) => Err(loss_error(ruby, report)),
    }
}

fn pixels_result(ruby: &Ruby, result: Result<&[u8], CoreLossReport>) -> Result<RString, Error> {
    match result {
        Ok(bytes) => Ok(ruby.str_from_slice(bytes)),
        Err(report) => Err(loss_error(ruby, report)),
    }
}

impl Surface {
    /// `Eikopixel::Surface.new(width:, height:, stride:, pixels:, palette: [],
    /// color_type: :rgba8, color_space: :srgb, icc_profile: nil)
    /// -> Eikopixel::Surface`
    ///
    /// Builds a surface from its fields. `pixels` is the row-major pixel
    /// buffer (a binary String or an Array of byte Integers) and `palette` an
    /// Array of `Eikopixel::PaletteEntry` (used when `color_type` is
    /// `:indexed8`). `color_type` and `color_space` accept the Symbols
    /// `Eikopixel::ColorType` and `Eikopixel::ColorSpace` name, or the Rust
    /// variant names as Strings. `icc_profile` is an optional
    /// `Eikopixel::IccProfile`.
    fn new(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let args = scan_args::<(), (), (), (), RHash, ()>(args)?;
        let kw = get_kwargs::<
            _,
            (Value, Value, Value, Value),
            (Option<Value>, Option<Value>, Option<Value>, Option<Value>),
            (),
        >(
            args.keywords,
            &["width", "height", "stride", "pixels"],
            &["palette", "color_type", "color_space", "icc_profile"],
        )?;
        let (width_value, height_value, stride_value, pixels_value) = kw.required;
        let (palette_value, color_type_value, color_space_value, icc_profile_value) = kw.optional;

        let width = u32_arg(ruby, width_value, "width")?;
        let height = u32_arg(ruby, height_value, "height")?;
        let stride = usize_arg(ruby, stride_value, "stride")?;
        let pixels = byte_content(ruby, pixels_value, "pixels")?;
        let palette = match non_nil(palette_value) {
            Some(value) => parse_palette(ruby, value)?,
            None => Vec::new(),
        };
        let color_type = match non_nil(color_type_value) {
            Some(value) => parse_color_type(ruby, value, "color_type")?,
            None => CoreColorType::Rgba8,
        };
        let color_space = match non_nil(color_space_value) {
            Some(value) => parse_color_space(ruby, value, "color_space")?,
            None => CoreColorSpace::Srgb,
        };
        let icc_profile = match non_nil(icc_profile_value) {
            Some(value) => Some(icc_profile_arg(ruby, value, "icc_profile")?),
            None => None,
        };
        Ok(Surface {
            inner: CoreSurface {
                width,
                height,
                stride,
                pixels,
                palette,
                color_type,
                color_space,
                icc_profile,
            },
        })
    }

    /// `Eikopixel::Surface.from_rgba8(width, height, pixels) -> Eikopixel::Surface`
    ///
    /// Builds a tightly packed RGBA-8 surface. Raises `Eikopixel::LossError`
    /// when the pixel buffer length is not `width * height * 4` bytes.
    fn from_rgba8(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_rgba8(width, height, pixels))
    }

    /// Builds a tightly packed RGB-8 surface (`color_space` `:srgb`).
    fn from_rgb8(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_rgb8(width, height, pixels))
    }

    /// Builds a tightly packed indexed-8 surface with its palette.
    fn from_indexed8(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let args = scan_args::<(Value, Value, Value, Value), (), (), (), (), ()>(args)?;
        let (width_value, height_value, pixels_value, palette_value) = args.required;
        let width = u32_arg(ruby, width_value, "width")?;
        let height = u32_arg(ruby, height_value, "height")?;
        let pixels = byte_content(ruby, pixels_value, "pixels")?;
        let palette = parse_palette(ruby, palette_value)?;
        surface_from_result(
            ruby,
            CoreSurface::from_indexed8(width, height, pixels, palette),
        )
    }

    /// Builds a tightly packed gray-8 surface (`color_space` `:gray`).
    fn from_gray8(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_gray8(width, height, pixels))
    }

    /// Builds a tightly packed gray+alpha-8 surface (`color_space` `:gray`).
    fn from_gray_alpha8(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_gray_alpha8(width, height, pixels))
    }

    /// Builds a tightly packed RGBA-16 surface (channels big-endian;
    /// `color_space` `:srgb`).
    fn from_rgba16(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_rgba16(width, height, pixels))
    }

    /// Builds a tightly packed RGB-16 surface (channels big-endian;
    /// `color_space` `:srgb`).
    fn from_rgb16(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_rgb16(width, height, pixels))
    }

    /// Builds a tightly packed gray-16 surface (channel big-endian;
    /// `color_space` `:gray`).
    fn from_gray16(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_gray16(width, height, pixels))
    }

    /// Builds a tightly packed gray+alpha-16 surface (channels big-endian;
    /// `color_space` `:gray`).
    fn from_gray_alpha16(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_gray_alpha16(width, height, pixels))
    }

    /// Builds a tightly packed CMYK-8 surface (`color_space` `:cmyk`).
    fn from_cmyk8(ruby: &Ruby, args: &[Value]) -> Result<Surface, Error> {
        let (width, height, pixels) = packed_args(ruby, args)?;
        surface_from_result(ruby, CoreSurface::from_cmyk8(width, height, pixels))
    }

    /// Returns a copy of this surface with a different colour space, keeping
    /// the pixel layout. This surface is unchanged.
    fn with_color_space(
        ruby: &Ruby,
        rb_self: &Surface,
        color_space_value: Value,
    ) -> Result<Surface, Error> {
        let color_space = parse_color_space(ruby, color_space_value, "color_space")?;
        Ok(Surface {
            inner: rb_self.inner.clone().with_color_space(color_space),
        })
    }

    /// Returns a copy of this surface carrying `profile`. This surface is
    /// unchanged.
    fn with_icc_profile(
        ruby: &Ruby,
        rb_self: &Surface,
        profile_value: Value,
    ) -> Result<Surface, Error> {
        let profile = icc_profile_arg(ruby, profile_value, "profile")?;
        Ok(Surface {
            inner: rb_self.inner.clone().with_icc_profile(profile),
        })
    }

    /// Surface width in pixels.
    fn width(&self) -> u32 {
        self.inner.width
    }

    /// Surface height in pixels.
    fn height(&self) -> u32 {
        self.inner.height
    }

    /// Bytes between the starts of consecutive rows in `pixels`.
    fn stride(&self) -> usize {
        self.inner.stride
    }

    /// The row-major pixel buffer as a binary String (ASCII-8BIT).
    fn pixels(ruby: &Ruby, rb_self: &Surface) -> RString {
        ruby.str_from_slice(&rb_self.inner.pixels)
    }

    /// The palette entries as `Eikopixel::PaletteEntry` objects; empty when
    /// `color_type` is not `:indexed8`.
    fn palette(ruby: &Ruby, rb_self: &Surface) -> Result<RArray, Error> {
        let array = ruby.ary_new_capa(rb_self.inner.palette.len());
        for entry in &rb_self.inner.palette {
            array.push(PaletteEntry { inner: *entry })?;
        }
        Ok(array)
    }

    /// Pixel layout: one of the `Eikopixel::ColorType` Symbols.
    fn color_type(ruby: &Ruby, rb_self: &Surface) -> Symbol {
        ruby.to_symbol(color_type_name(rb_self.inner.color_type))
    }

    /// Colour space: one of the `Eikopixel::ColorSpace` Symbols.
    fn color_space(ruby: &Ruby, rb_self: &Surface) -> Symbol {
        ruby.to_symbol(color_space_name(rb_self.inner.color_space))
    }

    /// The embedded ICC colour profile, or `nil`.
    fn icc_profile(rb_self: &Surface) -> Option<IccProfile> {
        rb_self
            .inner
            .icc_profile
            .clone()
            .map(|inner| IccProfile { inner })
    }

    /// The tightly packed pixel bytes, if this surface has exactly
    /// `color_type`. Raises `Eikopixel::LossError` otherwise.
    fn pixels_as(
        ruby: &Ruby,
        rb_self: &Surface,
        color_type_value: Value,
    ) -> Result<RString, Error> {
        let color_type = parse_color_type(ruby, color_type_value, "color_type")?;
        pixels_result(ruby, rb_self.inner.pixels_as(color_type))
    }

    /// The tightly packed RGBA-8 pixel bytes (ASCII-8BIT). Raises
    /// `Eikopixel::LossError` when the surface is not RGBA-8 or its stride and
    /// pixel buffer do not match its extent.
    fn rgba8_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.rgba8_pixels())
    }

    /// The tightly packed RGB-8 pixel bytes.
    fn rgb8_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.rgb8_pixels())
    }

    /// The tightly packed index bytes, if this surface is indexed-8.
    fn indexed8_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.indexed8_pixels())
    }

    /// The tightly packed gray-8 pixel bytes.
    fn gray8_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.gray8_pixels())
    }

    /// The tightly packed gray+alpha-8 pixel bytes.
    fn gray_alpha8_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.gray_alpha8_pixels())
    }

    /// The tightly packed RGBA-16 pixel bytes (big-endian).
    fn rgba16_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.rgba16_pixels())
    }

    /// The tightly packed RGB-16 pixel bytes (big-endian).
    fn rgb16_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.rgb16_pixels())
    }

    /// The tightly packed gray-16 pixel bytes (big-endian).
    fn gray16_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.gray16_pixels())
    }

    /// The tightly packed gray+alpha-16 pixel bytes (big-endian).
    fn gray_alpha16_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.gray_alpha16_pixels())
    }

    /// The tightly packed CMYK-8 pixel bytes.
    fn cmyk8_pixels(ruby: &Ruby, rb_self: &Surface) -> Result<RString, Error> {
        pixels_result(ruby, rb_self.inner.cmyk8_pixels())
    }

    /// The pixel at `(x, y)` as four RGBA-8 channels, if this surface is
    /// RGBA-8.
    fn rgba8_at(
        ruby: &Ruby,
        rb_self: &Surface,
        x_value: Value,
        y_value: Value,
    ) -> Result<RArray, Error> {
        let x = u32_arg(ruby, x_value, "x")?;
        let y = u32_arg(ruby, y_value, "y")?;
        let pixel = match rb_self.inner.rgba8_at(x, y) {
            Ok(pixel) => pixel,
            Err(report) => return Err(loss_error(ruby, report)),
        };
        let array = ruby.ary_new_capa(4);
        for channel in pixel {
            array.push(channel)?;
        }
        Ok(array)
    }

    /// The pixel at `(x, y)` as four RGBA-16 channels (big-endian in the
    /// buffer), if this surface is RGBA-16.
    fn rgba16_at(
        ruby: &Ruby,
        rb_self: &Surface,
        x_value: Value,
        y_value: Value,
    ) -> Result<RArray, Error> {
        let x = u32_arg(ruby, x_value, "x")?;
        let y = u32_arg(ruby, y_value, "y")?;
        let pixel = match rb_self.inner.rgba16_at(x, y) {
            Ok(pixel) => pixel,
            Err(report) => return Err(loss_error(ruby, report)),
        };
        let array = ruby.ary_new_capa(4);
        for channel in pixel {
            array.push(channel)?;
        }
        Ok(array)
    }

    /// Two surfaces are equal when their fields are equal.
    fn eq(&self, other: Value) -> bool {
        Obj::<Surface>::try_convert(other)
            .map(|other| other.inner == self.inner)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(rb_self: &Surface) -> u64 {
        let mut hasher = DefaultHasher::new();
        surface_hash_parts(&rb_self.inner).hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        let base = format!(
            "#<Eikopixel::Surface width={} height={} stride={} color_type={} color_space={}",
            self.inner.width,
            self.inner.height,
            self.inner.stride,
            color_type_name(self.inner.color_type),
            color_space_name(self.inner.color_space)
        );
        match &self.inner.icc_profile {
            Some(profile) => format!("{base} icc_profile={}>", icc_profile_inspect(profile)),
            None => format!("{base}>"),
        }
    }
}

fn surface_hash_parts(surface: &CoreSurface) -> Vec<u8> {
    let mut parts = Vec::new();
    parts.extend_from_slice(&surface.width.to_le_bytes());
    parts.extend_from_slice(&surface.height.to_le_bytes());
    parts.extend_from_slice(&(surface.stride as u64).to_le_bytes());
    parts.extend_from_slice(&(surface.pixels.len() as u64).to_le_bytes());
    parts.extend_from_slice(&surface.pixels);
    parts.extend_from_slice(&(surface.palette.len() as u64).to_le_bytes());
    for entry in &surface.palette {
        parts.extend_from_slice(&[entry.red, entry.green, entry.blue, entry.alpha]);
    }
    parts.push(color_type_code(surface.color_type));
    parts.push(color_space_code(surface.color_space));
    push_icc_profile_hash(&mut parts, &surface.icc_profile);
    parts
}

// ---------------------------------------------------------------------------
// Eikopixel::PaletteEntry — one palette entry, in channel order
// ---------------------------------------------------------------------------

/// A palette entry: red, green, blue and alpha, each 0..255.
#[magnus::wrap(
    class = "Eikopixel::PaletteEntry",
    free_immediately,
    size,
    frozen_shareable
)]
#[derive(Clone, Copy)]
struct PaletteEntry {
    inner: CorePaletteEntry,
}

impl PaletteEntry {
    /// `Eikopixel::PaletteEntry.new(red, green, blue, alpha) -> Eikopixel::PaletteEntry`
    fn new(ruby: &Ruby, args: &[Value]) -> Result<PaletteEntry, Error> {
        let args = scan_args::<(Value, Value, Value, Value), (), (), (), (), ()>(args)?;
        let (red, green, blue, alpha) = args.required;
        Ok(PaletteEntry {
            inner: CorePaletteEntry {
                red: u8_arg(ruby, red, "red")?,
                green: u8_arg(ruby, green, "green")?,
                blue: u8_arg(ruby, blue, "blue")?,
                alpha: u8_arg(ruby, alpha, "alpha")?,
            },
        })
    }

    /// The red channel (0..255).
    fn red(&self) -> u8 {
        self.inner.red
    }

    /// The green channel (0..255).
    fn green(&self) -> u8 {
        self.inner.green
    }

    /// The blue channel (0..255).
    fn blue(&self) -> u8 {
        self.inner.blue
    }

    /// The alpha channel (0..255).
    fn alpha(&self) -> u8 {
        self.inner.alpha
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<PaletteEntry>::try_convert(other)
            .map(|other| other.inner == self.inner)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        [
            self.inner.red,
            self.inner.green,
            self.inner.blue,
            self.inner.alpha,
        ]
        .hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        format!(
            "#<Eikopixel::PaletteEntry red={} green={} blue={} alpha={}>",
            self.inner.red, self.inner.green, self.inner.blue, self.inner.alpha
        )
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::FrameDelay — exact rational frame display delay
// ---------------------------------------------------------------------------

/// The display delay of a `Frame`, as an exact rational number of seconds.
#[magnus::wrap(
    class = "Eikopixel::FrameDelay",
    free_immediately,
    size,
    frozen_shareable
)]
#[derive(Clone, Copy)]
struct FrameDelay {
    inner: CoreFrameDelay,
}

impl FrameDelay {
    /// `Eikopixel::FrameDelay.new(numerator = 0, denominator = 1)
    /// -> Eikopixel::FrameDelay`
    ///
    /// A delay of `numerator / denominator` seconds. A zero denominator is
    /// normalized to one; `FrameDelay.new` is no delay (`0/1`).
    fn new(ruby: &Ruby, args: &[Value]) -> Result<FrameDelay, Error> {
        let args = scan_args::<(), (Option<Value>, Option<Value>), (), (), (), ()>(args)?;
        let (numerator_value, denominator_value) = args.optional;
        let numerator = match numerator_value {
            Some(value) => u32_arg(ruby, value, "numerator")?,
            None => 0,
        };
        let denominator = match denominator_value {
            Some(value) => u32_arg(ruby, value, "denominator")?,
            None => 1,
        };
        Ok(FrameDelay {
            inner: CoreFrameDelay::new(numerator, denominator),
        })
    }

    /// No delay (`0/1`).
    fn zero() -> FrameDelay {
        FrameDelay {
            inner: CoreFrameDelay::ZERO,
        }
    }

    /// Numerator of the delay fraction, in seconds.
    fn numerator(&self) -> u32 {
        self.inner.numerator
    }

    /// Denominator of the delay fraction.
    fn denominator(&self) -> u32 {
        self.inner.denominator
    }

    /// The delay in seconds.
    fn as_seconds(&self) -> f64 {
        self.inner.as_seconds()
    }

    /// Whether the delay is zero.
    fn is_zero(&self) -> bool {
        self.inner.is_zero()
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<FrameDelay>::try_convert(other)
            .map(|other| other.inner == self.inner)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (self.inner.numerator, self.inner.denominator).hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        format!(
            "#<Eikopixel::FrameDelay numerator={} denominator={}>",
            self.inner.numerator, self.inner.denominator
        )
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::LoopCount — how often a multi-frame sequence plays
// ---------------------------------------------------------------------------

/// How often a multi-frame sequence plays: a number of plays or forever.
#[magnus::wrap(
    class = "Eikopixel::LoopCount",
    free_immediately,
    size,
    frozen_shareable
)]
#[derive(Clone, Copy)]
struct LoopCount {
    inner: CoreLoopCount,
}

fn loop_count_text(loop_count: CoreLoopCount) -> String {
    match loop_count {
        CoreLoopCount::Times(count) => format!("times({count})"),
        CoreLoopCount::Forever => "forever".to_string(),
    }
}

impl LoopCount {
    /// `Eikopixel::LoopCount.new(count = 1) -> Eikopixel::LoopCount` — play
    /// the sequence `count` times (`LoopCount.new(1)` plays once).
    fn new(ruby: &Ruby, args: &[Value]) -> Result<LoopCount, Error> {
        let args = scan_args::<(), (Option<Value>,), (), (), (), ()>(args)?;
        let count = match args.optional.0 {
            Some(value) => u32_arg(ruby, value, "count")?,
            None => 1,
        };
        Ok(LoopCount {
            inner: CoreLoopCount::Times(count),
        })
    }

    /// `Eikopixel::LoopCount.times(count)` — play the sequence `count` times
    /// (`LoopCount.times(1)` plays once).
    fn times(ruby: &Ruby, count_value: Value) -> Result<LoopCount, Error> {
        let count = u32_arg(ruby, count_value, "count")?;
        Ok(LoopCount {
            inner: CoreLoopCount::Times(count),
        })
    }

    /// `Eikopixel::LoopCount.forever` — repeat the sequence indefinitely.
    fn forever() -> LoopCount {
        LoopCount {
            inner: CoreLoopCount::Forever,
        }
    }

    /// Whether the sequence repeats indefinitely.
    fn is_forever(&self) -> bool {
        matches!(self.inner, CoreLoopCount::Forever)
    }

    /// The number of plays, or `nil` for `LoopCount.forever`.
    fn count(&self) -> Option<u32> {
        match self.inner {
            CoreLoopCount::Times(count) => Some(count),
            CoreLoopCount::Forever => None,
        }
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<LoopCount>::try_convert(other)
            .map(|other| other.inner == self.inner)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        match self.inner {
            CoreLoopCount::Times(count) => {
                0u8.hash(&mut hasher);
                count.hash(&mut hasher);
            }
            CoreLoopCount::Forever => 1u8.hash(&mut hasher),
        }
        hasher.finish()
    }

    fn inspect(&self) -> String {
        format!("#<Eikopixel::LoopCount {}>", loop_count_text(self.inner))
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::Frame — one frame of a multi-frame raster
// ---------------------------------------------------------------------------

/// One frame of a multi-frame raster: its decoded pixels, placement, display
/// delay, disposal and blend.
#[magnus::wrap(class = "Eikopixel::Frame", free_immediately, size, frozen_shareable)]
#[derive(Clone)]
struct Frame {
    inner: CoreFrame,
}

fn frame_hash_parts(frame: &CoreFrame) -> Vec<u8> {
    let mut parts = surface_hash_parts(&frame.surface);
    parts.extend_from_slice(&frame.x.to_le_bytes());
    parts.extend_from_slice(&frame.y.to_le_bytes());
    parts.extend_from_slice(&frame.delay.numerator.to_le_bytes());
    parts.extend_from_slice(&frame.delay.denominator.to_le_bytes());
    parts.push(dispose_op_code(frame.dispose));
    parts.push(blend_op_code(frame.blend));
    parts
}

impl Frame {
    /// `Eikopixel::Frame.new(surface) -> Eikopixel::Frame`
    ///
    /// A full-canvas frame at the origin with no delay, keeping its pixels
    /// and replacing the canvas (`:keep`, `:source`).
    fn new(ruby: &Ruby, args: &[Value]) -> Result<Frame, Error> {
        let args = scan_args::<(Value,), (), (), (), (), ()>(args)?;
        let (surface_value,) = args.required;
        let surface = surface_arg(ruby, surface_value, "surface")?;
        Ok(Frame {
            inner: CoreFrame::new(surface),
        })
    }

    /// Returns a copy of this frame placed at `(x, y)` on the canvas.
    fn with_offset(
        ruby: &Ruby,
        rb_self: &Frame,
        x_value: Value,
        y_value: Value,
    ) -> Result<Frame, Error> {
        let x = u32_arg(ruby, x_value, "x")?;
        let y = u32_arg(ruby, y_value, "y")?;
        Ok(Frame {
            inner: rb_self.inner.clone().with_offset(x, y),
        })
    }

    /// Returns a copy of this frame with the display delay after it.
    fn with_delay(ruby: &Ruby, rb_self: &Frame, delay_value: Value) -> Result<Frame, Error> {
        let delay = frame_delay_arg(ruby, delay_value, "delay")?;
        Ok(Frame {
            inner: rb_self.inner.clone().with_delay(delay),
        })
    }

    /// Returns a copy of this frame with the disposal operation.
    fn with_dispose(ruby: &Ruby, rb_self: &Frame, dispose_value: Value) -> Result<Frame, Error> {
        let dispose = parse_dispose_op(ruby, dispose_value, "dispose")?;
        Ok(Frame {
            inner: rb_self.inner.clone().with_dispose(dispose),
        })
    }

    /// Returns a copy of this frame with the blend operation.
    fn with_blend(ruby: &Ruby, rb_self: &Frame, blend_value: Value) -> Result<Frame, Error> {
        let blend = parse_blend_op(ruby, blend_value, "blend")?;
        Ok(Frame {
            inner: rb_self.inner.clone().with_blend(blend),
        })
    }

    /// The frame's decoded pixels.
    fn surface(rb_self: &Frame) -> Surface {
        Surface {
            inner: rb_self.inner.surface.clone(),
        }
    }

    /// Canvas x position of the frame's top-left corner, in pixels.
    fn x(&self) -> u32 {
        self.inner.x
    }

    /// Canvas y position of the frame's top-left corner, in pixels.
    fn y(&self) -> u32 {
        self.inner.y
    }

    /// Display delay after this frame.
    fn delay(rb_self: &Frame) -> FrameDelay {
        FrameDelay {
            inner: rb_self.inner.delay,
        }
    }

    /// How the canvas is treated after this frame is displayed.
    fn dispose(ruby: &Ruby, rb_self: &Frame) -> Symbol {
        ruby.to_symbol(dispose_op_name(rb_self.inner.dispose))
    }

    /// How this frame's pixels are combined with the canvas.
    fn blend(ruby: &Ruby, rb_self: &Frame) -> Symbol {
        ruby.to_symbol(blend_op_name(rb_self.inner.blend))
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<Frame>::try_convert(other)
            .map(|other| other.inner == self.inner)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(rb_self: &Frame) -> u64 {
        let mut hasher = DefaultHasher::new();
        frame_hash_parts(&rb_self.inner).hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        format!(
            "#<Eikopixel::Frame x={} y={} width={} height={} delay={}/{} \
             dispose={} blend={}>",
            self.inner.x,
            self.inner.y,
            self.inner.surface.width,
            self.inner.surface.height,
            self.inner.delay.numerator,
            self.inner.delay.denominator,
            dispose_op_name(self.inner.dispose),
            blend_op_name(self.inner.blend)
        )
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::Animation — a format-free multi-frame raster
// ---------------------------------------------------------------------------

/// A format-free multi-frame raster: an ordered run of `Frame`s composited
/// onto a shared canvas.
///
/// An `Animation` is mutable: `push_frame` appends to it and the `with_*`
/// builders set a field and return the same animation for chaining.
#[magnus::wrap(class = "Eikopixel::Animation", free_immediately, size)]
struct Animation {
    inner: RefCell<CoreAnimation>,
}

fn animation_hash_parts(animation: &CoreAnimation) -> Vec<u8> {
    let mut parts = Vec::new();
    parts.extend_from_slice(&animation.width.to_le_bytes());
    parts.extend_from_slice(&animation.height.to_le_bytes());
    parts.extend_from_slice(&(animation.frames.len() as u64).to_le_bytes());
    for frame in &animation.frames {
        let frame_parts = frame_hash_parts(frame);
        parts.extend_from_slice(&(frame_parts.len() as u64).to_le_bytes());
        parts.extend_from_slice(&frame_parts);
    }
    match animation.loop_count {
        CoreLoopCount::Times(count) => {
            parts.push(0);
            parts.extend_from_slice(&count.to_le_bytes());
        }
        CoreLoopCount::Forever => parts.push(1),
    }
    parts.push(color_space_code(animation.color_space));
    push_icc_profile_hash(&mut parts, &animation.icc_profile);
    match &animation.poster {
        Some(poster) => {
            parts.push(1);
            parts.extend_from_slice(&(surface_hash_parts(poster).len() as u64).to_le_bytes());
            parts.extend_from_slice(&surface_hash_parts(poster));
        }
        None => parts.push(0),
    }
    parts
}

impl Animation {
    /// `Eikopixel::Animation.new(width, height) -> Eikopixel::Animation`
    ///
    /// An empty animation over a `width` x `height` canvas that plays once
    /// (`LoopCount.times(1)`, colour space `:srgb`, no ICC profile, no
    /// poster).
    fn new(ruby: &Ruby, args: &[Value]) -> Result<Animation, Error> {
        let args = scan_args::<(Value, Value), (), (), (), (), ()>(args)?;
        let (width_value, height_value) = args.required;
        let width = u32_arg(ruby, width_value, "width")?;
        let height = u32_arg(ruby, height_value, "height")?;
        Ok(Animation {
            inner: RefCell::new(CoreAnimation::new(width, height)),
        })
    }

    /// Appends a frame.
    fn push_frame(ruby: &Ruby, rb_self: &Animation, frame_value: Value) -> Result<(), Error> {
        let frame = frame_arg(ruby, frame_value, "frame")?;
        rb_self.inner.borrow_mut().push_frame(frame);
        Ok(())
    }

    /// The number of frames.
    fn frame_count(&self) -> usize {
        self.inner.borrow().frame_count()
    }

    /// Sets how often the sequence plays; returns this animation.
    fn with_loop_count(
        ruby: &Ruby,
        rb_self: Obj<Animation>,
        loop_count_value: Value,
    ) -> Result<Obj<Animation>, Error> {
        let loop_count = loop_count_arg(ruby, loop_count_value, "loop_count")?;
        rb_self.inner.borrow_mut().loop_count = loop_count;
        Ok(rb_self)
    }

    /// Appends a frame; returns this animation.
    fn with_frame(
        ruby: &Ruby,
        rb_self: Obj<Animation>,
        frame_value: Value,
    ) -> Result<Obj<Animation>, Error> {
        let frame = frame_arg(ruby, frame_value, "frame")?;
        rb_self.inner.borrow_mut().push_frame(frame);
        Ok(rb_self)
    }

    /// Sets the colour space shared by the frames; returns this animation.
    fn with_color_space(
        ruby: &Ruby,
        rb_self: Obj<Animation>,
        color_space_value: Value,
    ) -> Result<Obj<Animation>, Error> {
        let color_space = parse_color_space(ruby, color_space_value, "color_space")?;
        rb_self.inner.borrow_mut().color_space = color_space;
        Ok(rb_self)
    }

    /// Attaches an ICC colour profile shared by the frames; returns this
    /// animation.
    fn with_icc_profile(
        ruby: &Ruby,
        rb_self: Obj<Animation>,
        profile_value: Value,
    ) -> Result<Obj<Animation>, Error> {
        let profile = icc_profile_arg(ruby, profile_value, "profile")?;
        rb_self.inner.borrow_mut().icc_profile = Some(profile);
        Ok(rb_self)
    }

    /// Sets the still image for decoders that do not play the sequence;
    /// returns this animation.
    fn with_poster(
        ruby: &Ruby,
        rb_self: Obj<Animation>,
        poster_value: Value,
    ) -> Result<Obj<Animation>, Error> {
        let poster = surface_arg(ruby, poster_value, "poster")?;
        rb_self.inner.borrow_mut().poster = Some(poster);
        Ok(rb_self)
    }

    /// Canvas width in pixels.
    fn width(&self) -> u32 {
        self.inner.borrow().width
    }

    /// Canvas height in pixels.
    fn height(&self) -> u32 {
        self.inner.borrow().height
    }

    /// The frames in display order (a fresh Array on every access).
    fn frames(ruby: &Ruby, rb_self: &Animation) -> Result<RArray, Error> {
        let frames: Vec<CoreFrame> = rb_self.inner.borrow().frames.clone();
        let array = ruby.ary_new_capa(frames.len());
        for frame in frames {
            array.push(Frame { inner: frame })?;
        }
        Ok(array)
    }

    /// How often the sequence plays.
    fn loop_count(rb_self: &Animation) -> LoopCount {
        LoopCount {
            inner: rb_self.inner.borrow().loop_count,
        }
    }

    /// The colour space shared by the frames.
    fn color_space(ruby: &Ruby, rb_self: &Animation) -> Symbol {
        ruby.to_symbol(color_space_name(rb_self.inner.borrow().color_space))
    }

    /// The embedded ICC colour profile shared by the frames, or `nil`.
    fn icc_profile(rb_self: &Animation) -> Option<IccProfile> {
        let profile = rb_self.inner.borrow().icc_profile.clone();
        profile.map(|inner| IccProfile { inner })
    }

    /// The still image for decoders that do not play the sequence, or `nil`.
    fn poster(rb_self: &Animation) -> Option<Surface> {
        let poster = rb_self.inner.borrow().poster.clone();
        poster.map(|inner| Surface { inner })
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<Animation>::try_convert(other)
            .map(|other| *other.inner.borrow() == *self.inner.borrow())
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(rb_self: &Animation) -> u64 {
        let mut hasher = DefaultHasher::new();
        animation_hash_parts(&rb_self.inner.borrow()).hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        let animation = self.inner.borrow();
        format!(
            "#<Eikopixel::Animation width={} height={} frames={} loop_count={}>",
            animation.width,
            animation.height,
            animation.frames.len(),
            loop_count_text(animation.loop_count)
        )
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::LossEntry — one recorded loss
// ---------------------------------------------------------------------------

/// One recorded loss: a stable machine-readable code and a human-readable
/// detail.
///
/// The `eikopixel` 0.2 crate records losses as message strings only, so
/// `code` is `nil` for entries produced by the crate.
#[magnus::wrap(
    class = "Eikopixel::LossEntry",
    free_immediately,
    size,
    frozen_shareable
)]
#[derive(Clone)]
struct LossEntry {
    code: Option<String>,
    detail: String,
}

impl LossEntry {
    /// `Eikopixel::LossEntry.new(detail, code = nil) -> Eikopixel::LossEntry`
    ///
    /// One recorded loss: a human-readable detail and an optional stable
    /// machine-readable code.
    fn new(ruby: &Ruby, args: &[Value]) -> Result<LossEntry, Error> {
        let args = scan_args::<(Value,), (Option<Value>,), (), (), (), ()>(args)?;
        let (detail_value,) = args.required;
        let (code_value,) = args.optional;
        let detail = coerce_string(ruby, detail_value, "detail")?;
        let code = match non_nil(code_value) {
            Some(value) => Some(coerce_string(ruby, value, "code")?),
            None => None,
        };
        Ok(LossEntry { code, detail })
    }

    fn from_detail(detail: &str) -> Self {
        LossEntry {
            code: None,
            detail: detail.to_string(),
        }
    }

    /// The stable machine-readable loss code; `nil` when the source report
    /// carries only a message.
    fn code(&self) -> Option<String> {
        self.code.clone()
    }

    /// The human-readable detail.
    fn detail(&self) -> String {
        self.detail.clone()
    }

    fn to_s(&self) -> String {
        self.detail.clone()
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<LossEntry>::try_convert(other)
            .map(|other| other.code == self.code && other.detail == self.detail)
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.code.hash(&mut hasher);
        self.detail.hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        match &self.code {
            Some(code) => format!(
                "#<Eikopixel::LossEntry code={:?} detail={:?}>",
                code, self.detail
            ),
            None => format!("#<Eikopixel::LossEntry detail={:?}>", self.detail),
        }
    }
}

// ---------------------------------------------------------------------------
// Eikopixel::LossReport — what a projection lost or refused
// ---------------------------------------------------------------------------

/// The report a projection carries: empty when faithful, one message per loss
/// when loud. It doubles as the projection error: a projection that cannot
/// run answers with a report whose message explains the failure.
#[magnus::wrap(class = "Eikopixel::LossReport", free_immediately, size)]
struct LossReport {
    inner: RefCell<CoreLossReport>,
}

impl LossReport {
    fn from_core(report: CoreLossReport) -> Self {
        LossReport {
            inner: RefCell::new(report),
        }
    }

    /// `Eikopixel::LossReport.new -> Eikopixel::LossReport` — the empty,
    /// faithful report.
    fn new() -> Self {
        LossReport::from_core(CoreLossReport::new())
    }

    /// `Eikopixel::LossReport.single(loss) -> Eikopixel::LossReport` — a
    /// report holding one loss message.
    fn single(ruby: &Ruby, value: Value) -> Result<Self, Error> {
        let loss = coerce_string(ruby, value, "loss")?;
        Ok(LossReport::from_core(CoreLossReport::single(loss)))
    }

    /// Appends one loss message to the report.
    fn push(ruby: &Ruby, rb_self: &LossReport, value: Value) -> Result<(), Error> {
        let loss = coerce_string(ruby, value, "loss")?;
        rb_self.inner.borrow_mut().push(loss);
        Ok(())
    }

    /// Whether the projection was faithful (no recorded losses).
    fn faithful(&self) -> bool {
        self.inner.borrow().is_faithful()
    }

    /// The recorded losses in order, as `Eikopixel::LossEntry` objects.
    fn entries(ruby: &Ruby, rb_self: &LossReport) -> Result<RArray, Error> {
        let report = rb_self.inner.borrow();
        let array = ruby.ary_new_capa(report.losses().len());
        for loss in report.losses() {
            array.push(LossEntry::from_detail(loss))?;
        }
        Ok(array)
    }

    /// The recorded loss messages in order.
    fn losses(ruby: &Ruby, rb_self: &LossReport) -> Result<RArray, Error> {
        let report = rb_self.inner.borrow();
        let array = ruby.ary_new_capa(report.losses().len());
        for loss in report.losses() {
            array.push(ruby.str_new(loss))?;
        }
        Ok(array)
    }

    /// The recorded loss messages in order (the crate's consuming
    /// `into_losses`; in Ruby `losses` returns a fresh Array as well).
    fn into_losses(ruby: &Ruby, rb_self: &LossReport) -> Result<RArray, Error> {
        Self::losses(ruby, rb_self)
    }

    /// The human-readable report: `"no loss"` when faithful, otherwise the
    /// messages joined by `"; "`.
    fn to_s(&self) -> String {
        self.inner.borrow().to_string()
    }

    fn eq(&self, other: Value) -> bool {
        Obj::<LossReport>::try_convert(other)
            .map(|other| *other.inner.borrow() == *self.inner.borrow())
            .unwrap_or(false)
    }

    fn eql(&self, other: Value) -> bool {
        self.eq(other)
    }

    fn hash(rb_self: &LossReport) -> u64 {
        let mut hasher = DefaultHasher::new();
        rb_self.inner.borrow().losses().hash(&mut hasher);
        hasher.finish()
    }

    fn inspect(&self) -> String {
        let report = self.inner.borrow();
        if report.is_faithful() {
            return "#<Eikopixel::LossReport faithful>".to_string();
        }
        format!("#<Eikopixel::LossReport [{}]>", report.losses().join("; "))
    }
}

// ---------------------------------------------------------------------------
// Extension init
// ---------------------------------------------------------------------------

/// Declares the extension Ractor-safe.
///
/// The crate keeps no `static`, `OnceLock`, `Mutex` or thread-local state:
/// every method is a pure function over its arguments or over the model data
/// owned by the wrapped object. The `RefCell` inside `LossReport` and
/// `Animation` is per-object interior mutability for its mutating methods
/// (`push`, `push_frame`, `with_*`), and an instance is reachable from one
/// Ractor only (those two types are never shareable, so they are never passed
/// between Ractors). The immutable value types are `frozen_shareable`: a
/// frozen `Surface`, `PaletteEntry`, `IccProfile`, `FrameDelay`, `LoopCount`,
/// `Frame` or `LossEntry` exposes only read-only methods and carries no Ruby
/// references, so it can be shared across Ractors. Marking the extension safe
/// therefore exposes no shared mutable state.
///
/// CRuby gates extension methods behind this flag by default; magnus 0.9 does
/// not expose `RB_EXT_RACTOR_SAFE`, so the rb-sys binding is called directly.
/// It has to run before the first `define_method`-family call of the init.
/// The symbol is in every Ruby this gem supports (it ships since 3.0).
fn declare_ractor_safe() {
    unsafe { rb_sys::rb_ext_ractor_safe(true) };
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    declare_ractor_safe();

    let eikopixel = ruby.define_module("Eikopixel")?;

    let color_type = eikopixel.define_module("ColorType")?;
    for variant in COLOR_TYPES {
        let constant = color_type_name(variant).to_uppercase();
        color_type.const_set(constant, ruby.to_symbol(color_type_name(variant)))?;
    }
    color_type
        .define_singleton_method("bytes_per_pixel", function!(color_type_bytes_per_pixel, 1))?;
    color_type.define_singleton_method("channels", function!(color_type_channels, 1))?;
    color_type.define_singleton_method("channel_bits", function!(color_type_channel_bits, 1))?;
    color_type.define_singleton_method("is_indexed?", function!(color_type_is_indexed, 1))?;
    color_type.define_singleton_method("indexed?", function!(color_type_is_indexed, 1))?;
    color_type.define_singleton_method("label", function!(color_type_label, 1))?;

    let color_space = eikopixel.define_module("ColorSpace")?;
    for variant in COLOR_SPACES {
        let constant = color_space_name(variant).to_uppercase();
        color_space.const_set(constant, ruby.to_symbol(color_space_name(variant)))?;
    }

    let dispose_op = eikopixel.define_module("DisposeOp")?;
    for variant in DISPOSE_OPS {
        let constant = dispose_op_name(variant).to_uppercase();
        dispose_op.const_set(constant, ruby.to_symbol(dispose_op_name(variant)))?;
    }

    let blend_op = eikopixel.define_module("BlendOp")?;
    for variant in BLEND_OPS {
        let constant = blend_op_name(variant).to_uppercase();
        blend_op.const_set(constant, ruby.to_symbol(blend_op_name(variant)))?;
    }

    let surface = eikopixel.define_class("Surface", ruby.class_object())?;
    let palette_entry = eikopixel.define_class("PaletteEntry", ruby.class_object())?;
    let icc_profile = eikopixel.define_class("IccProfile", ruby.class_object())?;
    let frame_delay = eikopixel.define_class("FrameDelay", ruby.class_object())?;
    let loop_count = eikopixel.define_class("LoopCount", ruby.class_object())?;
    let frame = eikopixel.define_class("Frame", ruby.class_object())?;
    let animation = eikopixel.define_class("Animation", ruby.class_object())?;
    let loss_entry = eikopixel.define_class("LossEntry", ruby.class_object())?;
    let loss_report = eikopixel.define_class("LossReport", ruby.class_object())?;

    surface.define_singleton_method("new", function!(Surface::new, -1))?;
    surface.define_singleton_method("from_rgba8", function!(Surface::from_rgba8, -1))?;
    surface.define_singleton_method("from_rgb8", function!(Surface::from_rgb8, -1))?;
    surface.define_singleton_method("from_indexed8", function!(Surface::from_indexed8, -1))?;
    surface.define_singleton_method("from_gray8", function!(Surface::from_gray8, -1))?;
    surface
        .define_singleton_method("from_gray_alpha8", function!(Surface::from_gray_alpha8, -1))?;
    surface.define_singleton_method("from_rgba16", function!(Surface::from_rgba16, -1))?;
    surface.define_singleton_method("from_rgb16", function!(Surface::from_rgb16, -1))?;
    surface.define_singleton_method("from_gray16", function!(Surface::from_gray16, -1))?;
    surface.define_singleton_method(
        "from_gray_alpha16",
        function!(Surface::from_gray_alpha16, -1),
    )?;
    surface.define_singleton_method("from_cmyk8", function!(Surface::from_cmyk8, -1))?;
    surface.define_method("with_color_space", method!(Surface::with_color_space, 1))?;
    surface.define_method("with_icc_profile", method!(Surface::with_icc_profile, 1))?;
    surface.define_method("width", method!(Surface::width, 0))?;
    surface.define_method("height", method!(Surface::height, 0))?;
    surface.define_method("stride", method!(Surface::stride, 0))?;
    surface.define_method("pixels", method!(Surface::pixels, 0))?;
    surface.define_method("palette", method!(Surface::palette, 0))?;
    surface.define_method("color_type", method!(Surface::color_type, 0))?;
    surface.define_method("color_space", method!(Surface::color_space, 0))?;
    surface.define_method("icc_profile", method!(Surface::icc_profile, 0))?;
    surface.define_method("pixels_as", method!(Surface::pixels_as, 1))?;
    surface.define_method("rgba8_pixels", method!(Surface::rgba8_pixels, 0))?;
    surface.define_method("rgb8_pixels", method!(Surface::rgb8_pixels, 0))?;
    surface.define_method("indexed8_pixels", method!(Surface::indexed8_pixels, 0))?;
    surface.define_method("gray8_pixels", method!(Surface::gray8_pixels, 0))?;
    surface.define_method(
        "gray_alpha8_pixels",
        method!(Surface::gray_alpha8_pixels, 0),
    )?;
    surface.define_method("rgba16_pixels", method!(Surface::rgba16_pixels, 0))?;
    surface.define_method("rgb16_pixels", method!(Surface::rgb16_pixels, 0))?;
    surface.define_method("gray16_pixels", method!(Surface::gray16_pixels, 0))?;
    surface.define_method(
        "gray_alpha16_pixels",
        method!(Surface::gray_alpha16_pixels, 0),
    )?;
    surface.define_method("cmyk8_pixels", method!(Surface::cmyk8_pixels, 0))?;
    surface.define_method("rgba8_at", method!(Surface::rgba8_at, 2))?;
    surface.define_method("rgba16_at", method!(Surface::rgba16_at, 2))?;
    surface.define_method("==", method!(Surface::eq, 1))?;
    surface.define_method("eql?", method!(Surface::eql, 1))?;
    surface.define_method("hash", method!(Surface::hash, 0))?;
    surface.define_method("inspect", method!(Surface::inspect, 0))?;

    palette_entry.define_singleton_method("new", function!(PaletteEntry::new, -1))?;
    palette_entry.define_method("red", method!(PaletteEntry::red, 0))?;
    palette_entry.define_method("green", method!(PaletteEntry::green, 0))?;
    palette_entry.define_method("blue", method!(PaletteEntry::blue, 0))?;
    palette_entry.define_method("alpha", method!(PaletteEntry::alpha, 0))?;
    palette_entry.define_method("==", method!(PaletteEntry::eq, 1))?;
    palette_entry.define_method("eql?", method!(PaletteEntry::eql, 1))?;
    palette_entry.define_method("hash", method!(PaletteEntry::hash, 0))?;
    palette_entry.define_method("inspect", method!(PaletteEntry::inspect, 0))?;

    icc_profile.define_singleton_method("new", function!(IccProfile::new, -1))?;
    icc_profile.define_singleton_method("named", function!(IccProfile::named, 2))?;
    icc_profile.define_method("data", method!(IccProfile::data, 0))?;
    icc_profile.define_method("name", method!(IccProfile::name, 0))?;
    icc_profile.define_method("==", method!(IccProfile::eq, 1))?;
    icc_profile.define_method("eql?", method!(IccProfile::eql, 1))?;
    icc_profile.define_method("hash", method!(IccProfile::hash, 0))?;
    icc_profile.define_method("inspect", method!(IccProfile::inspect, 0))?;

    frame_delay.define_singleton_method("new", function!(FrameDelay::new, -1))?;
    frame_delay.define_singleton_method("zero", function!(FrameDelay::zero, 0))?;
    frame_delay.define_method("numerator", method!(FrameDelay::numerator, 0))?;
    frame_delay.define_method("denominator", method!(FrameDelay::denominator, 0))?;
    frame_delay.define_method("as_seconds", method!(FrameDelay::as_seconds, 0))?;
    frame_delay.define_method("is_zero?", method!(FrameDelay::is_zero, 0))?;
    frame_delay.define_method("zero?", method!(FrameDelay::is_zero, 0))?;
    frame_delay.define_method("==", method!(FrameDelay::eq, 1))?;
    frame_delay.define_method("eql?", method!(FrameDelay::eql, 1))?;
    frame_delay.define_method("hash", method!(FrameDelay::hash, 0))?;
    frame_delay.define_method("inspect", method!(FrameDelay::inspect, 0))?;
    let delay_zero = ruby.obj_wrap(FrameDelay::zero());
    delay_zero.freeze();
    frame_delay.const_set("ZERO", delay_zero)?;

    loop_count.define_singleton_method("new", function!(LoopCount::new, -1))?;
    loop_count.define_singleton_method("times", function!(LoopCount::times, 1))?;
    loop_count.define_singleton_method("forever", function!(LoopCount::forever, 0))?;
    loop_count.define_method("is_forever?", method!(LoopCount::is_forever, 0))?;
    loop_count.define_method("forever?", method!(LoopCount::is_forever, 0))?;
    loop_count.define_method("count", method!(LoopCount::count, 0))?;
    loop_count.define_method("==", method!(LoopCount::eq, 1))?;
    loop_count.define_method("eql?", method!(LoopCount::eql, 1))?;
    loop_count.define_method("hash", method!(LoopCount::hash, 0))?;
    loop_count.define_method("inspect", method!(LoopCount::inspect, 0))?;
    let forever = ruby.obj_wrap(LoopCount::forever());
    forever.freeze();
    loop_count.const_set("FOREVER", forever)?;

    frame.define_singleton_method("new", function!(Frame::new, -1))?;
    frame.define_method("with_offset", method!(Frame::with_offset, 2))?;
    frame.define_method("with_delay", method!(Frame::with_delay, 1))?;
    frame.define_method("with_dispose", method!(Frame::with_dispose, 1))?;
    frame.define_method("with_blend", method!(Frame::with_blend, 1))?;
    frame.define_method("surface", method!(Frame::surface, 0))?;
    frame.define_method("x", method!(Frame::x, 0))?;
    frame.define_method("y", method!(Frame::y, 0))?;
    frame.define_method("delay", method!(Frame::delay, 0))?;
    frame.define_method("dispose", method!(Frame::dispose, 0))?;
    frame.define_method("blend", method!(Frame::blend, 0))?;
    frame.define_method("==", method!(Frame::eq, 1))?;
    frame.define_method("eql?", method!(Frame::eql, 1))?;
    frame.define_method("hash", method!(Frame::hash, 0))?;
    frame.define_method("inspect", method!(Frame::inspect, 0))?;

    animation.define_singleton_method("new", function!(Animation::new, -1))?;
    animation.define_method("push_frame", method!(Animation::push_frame, 1))?;
    animation.define_method("frame_count", method!(Animation::frame_count, 0))?;
    animation.define_method("with_loop_count", method!(Animation::with_loop_count, 1))?;
    animation.define_method("with_frame", method!(Animation::with_frame, 1))?;
    animation.define_method("with_color_space", method!(Animation::with_color_space, 1))?;
    animation.define_method("with_icc_profile", method!(Animation::with_icc_profile, 1))?;
    animation.define_method("with_poster", method!(Animation::with_poster, 1))?;
    animation.define_method("width", method!(Animation::width, 0))?;
    animation.define_method("height", method!(Animation::height, 0))?;
    animation.define_method("frames", method!(Animation::frames, 0))?;
    animation.define_method("loop_count", method!(Animation::loop_count, 0))?;
    animation.define_method("color_space", method!(Animation::color_space, 0))?;
    animation.define_method("icc_profile", method!(Animation::icc_profile, 0))?;
    animation.define_method("poster", method!(Animation::poster, 0))?;
    animation.define_method("==", method!(Animation::eq, 1))?;
    animation.define_method("eql?", method!(Animation::eql, 1))?;
    animation.define_method("hash", method!(Animation::hash, 0))?;
    animation.define_method("inspect", method!(Animation::inspect, 0))?;

    loss_entry.define_singleton_method("new", function!(LossEntry::new, -1))?;
    loss_entry.define_method("code", method!(LossEntry::code, 0))?;
    loss_entry.define_method("detail", method!(LossEntry::detail, 0))?;
    loss_entry.define_method("to_s", method!(LossEntry::to_s, 0))?;
    loss_entry.define_method("==", method!(LossEntry::eq, 1))?;
    loss_entry.define_method("eql?", method!(LossEntry::eql, 1))?;
    loss_entry.define_method("hash", method!(LossEntry::hash, 0))?;
    loss_entry.define_method("inspect", method!(LossEntry::inspect, 0))?;

    loss_report.define_singleton_method("new", function!(LossReport::new, 0))?;
    loss_report.define_singleton_method("single", function!(LossReport::single, 1))?;
    loss_report.define_method("push", method!(LossReport::push, 1))?;
    loss_report.define_method("faithful?", method!(LossReport::faithful, 0))?;
    loss_report.define_method("entries", method!(LossReport::entries, 0))?;
    loss_report.define_method("losses", method!(LossReport::losses, 0))?;
    loss_report.define_method("into_losses", method!(LossReport::into_losses, 0))?;
    loss_report.define_method("to_s", method!(LossReport::to_s, 0))?;
    loss_report.define_method("==", method!(LossReport::eq, 1))?;
    loss_report.define_method("eql?", method!(LossReport::eql, 1))?;
    loss_report.define_method("hash", method!(LossReport::hash, 0))?;
    loss_report.define_method("inspect", method!(LossReport::inspect, 0))?;

    Ok(())
}
