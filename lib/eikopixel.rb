# frozen_string_literal: true

require "eikopixel/version"
require "eikopixel/loss_error"

# The native extension defines Eikopixel::Surface, Eikopixel::PaletteEntry,
# Eikopixel::IccProfile, Eikopixel::FrameDelay, Eikopixel::LoopCount,
# Eikopixel::Frame, Eikopixel::Animation, Eikopixel::LossEntry,
# Eikopixel::LossReport, Eikopixel::ColorType, Eikopixel::ColorSpace,
# Eikopixel::DisposeOp and Eikopixel::BlendOp.
# Platform gems carry one precompiled extension per Ruby ABI under
# lib/eikopixel/<major>.<minor>/; a source checkout has it at
# lib/eikopixel/eikopixel_ruby.
ruby_abi = RUBY_VERSION.split(".").take(2).join(".")
begin
  require "eikopixel/#{ruby_abi}/eikopixel_ruby"
rescue LoadError
  require "eikopixel/eikopixel_ruby"
end
require "eikopixel/hooks"

# The Eikogram Pixel Model (the format-free raster surface) and the
# `eikopixel` command for the eikopixel raster family.
#
# The raster super-model is the native binding to the `eikopixel` Rust crate:
#
#   pixels = "\x07\x00\x00\xff\x07\x00\x00\xff".b
#   surface = Eikopixel::Surface.from_rgba8(2, 1, pixels)
#   surface.width        # => 2
#   surface.height       # => 1
#   surface.stride       # => 8
#   surface.pixels       # => the row-major pixel bytes (ASCII-8BIT)
#   surface.palette      # => Array of Eikopixel::PaletteEntry
#   surface.color_type   # => :rgba8 (Eikopixel::ColorType::RGBA8)
#   surface.color_space  # => :srgb (Eikopixel::ColorSpace::SRGB)
#   surface.icc_profile  # => nil or an Eikopixel::IccProfile
#   surface.rgba8_pixels # => the tightly packed RGBA-8 bytes
#
# The 0.2 vocabulary adds 16-bit and CMYK layouts, `IccProfile`, geometry
# helpers on `Eikopixel::ColorType` (`bytes_per_pixel`, `channels`,
# `channel_bits`, `indexed?`/`is_indexed?`, `label`), the `from_*` packed
# constructors, per-layout pixel accessors and `pixels_as`/`rgba8_at`/
# `rgba16_at`, plus multi-frame framing through `FrameDelay`, `LoopCount`,
# `Frame`, `Animation`, `Eikopixel::DisposeOp` and `Eikopixel::BlendOp`.
# `LossEntry` is one recorded entry of a `LossReport` (`#entries`).
#
# A surface that cannot be built, or whose pixels cannot be read as the
# requested colour type, raises Eikopixel::LossError carrying the
# Eikopixel::LossReport (#faithful?, #entries, #losses, #push). The
# `Eikopixel::ToNativeSurface` and `Eikopixel::ToAnimation` modules are the
# Ruby hooks for format models projecting into a Surface or an Animation.
#
# The `eikopixel` command validates PNG, MNG and JNG streams through the
# eikopixel-png gem:
#
#   eikopixel validate FILE... [--profile NAME] [--json]
#   eikopixel profiles [--json]
#   eikopixel --version
module Eikopixel
  # The command-line layer. It stays behind an autoload so that requiring the
  # model does not pay for the CLI's option parsing: a worker Ractor on
  # Ruby < 3.4 cannot autoload, so a process that names `Eikopixel::CLI` from
  # a worker touches the constant in the main Ractor first.
  autoload :CLI, "eikopixel/cli"

  # Loads the eikopixel-png conformance validator so that a worker Ractor can
  # validate: a `require` runs in the main Ractor only (RubyGems guards it
  # with a process-wide activation monitor that is not shareable), so the
  # loading has to happen before the workers are spawned.
  def self.load_validators
    require "eikopixel/png"
    nil
  end
end
