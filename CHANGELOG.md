# Changelog

All notable changes to `eikopixel` will be documented in this file.

The format is based on [Keep a Changelog](http://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](http://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Bumped the native `eikopixel` Rust crate dependency from 0.1.1 to 0.2.1,
  exposing the 0.2 raster vocabulary additively while keeping the existing
  API and `eikopixel` command compatible.
- Declare the `eikopixel_ruby` extension Ractor-safe (`rb_ext_ractor_safe` in
  its init), so a worker Ractor can build and read `Eikopixel::Surface`,
  `Eikopixel::PaletteEntry` and `Eikopixel::LossReport`. The CLI's lazy
  `require` of `eikopixel-png` now runs in the main Ractor only, and
  `Eikopixel.load_validators` loads the validator for the workers. The
  immutable value types are frozen-shareable, so `Eikopixel::FrameDelay::ZERO`,
  `Eikopixel::LoopCount::FOREVER` and frozen surfaces can be shared.

### Added

- The Eikogram Pixel Model native bindings (magnus + rb_sys over the
  `eikopixel` Rust crate): `Eikopixel::Surface` (including `Surface.from_rgba8`
  and `Surface#rgba8_pixels`), `Eikopixel::ColorType`,
  `Eikopixel::ColorSpace`, `Eikopixel::PaletteEntry`, `Eikopixel::LossReport`
  and `Eikopixel::LossError`.
- 0.2 colour vocabulary: `ColorType` 16-bit variants (`:rgba16`, `:rgb16`,
  `:gray16`, `:gray_alpha16`) and `:cmyk8`; `ColorSpace` `:gray` and `:cmyk`;
  geometry helpers `ColorType.bytes_per_pixel`, `.channels`,
  `.channel_bits`, `.is_indexed?`/`.indexed?` and `.label`.
- `Eikopixel::Surface` packed constructors `from_rgb8`, `from_indexed8`,
  `from_gray8`, `from_gray_alpha8`, `from_rgba16`, `from_rgb16`,
  `from_gray16`, `from_gray_alpha16` and `from_cmyk8`; per-layout
  `*_pixels` accessors, `pixels_as`, `rgba8_at` and `rgba16_at`;
  `with_color_space`, `with_icc_profile`, `icc_profile` and the
  `icc_profile:` keyword on `Surface.new`.
- `Eikopixel::IccProfile`; `Eikopixel::FrameDelay`, `Eikopixel::LoopCount`,
  `Eikopixel::Frame` and `Eikopixel::Animation` with `DisposeOp` and `BlendOp`
  constants; `Eikopixel::LossEntry` and `LossReport#entries`; and the
  `Eikopixel::ToNativeSurface` / `Eikopixel::ToAnimation` Ruby projection
  hooks.
- Precompiled platform gems alongside the plain ruby-platform source gem.
- Updated the repository URLs to `eikopixel-ruby`.

## [0.1.0] - 2026-12-23

### Added

- The `eikopixel` command (`exe/eikopixel`): `validate FILE... [--profile NAME] [--json]`
  runs the eikopixel-png conformance validator over PNG, MNG and JNG files and
  reports the checks that ran (`signature`, `chunks`, `sequence`, and `profile`
  when a profile is selected); `profiles [--json]` lists the validation
  profiles; `--version` prints the version.
- Exit status 0 conformant, 1 nonconformant, 2 operational error.
- Depends on `eikopixel-png` (`~> 0.2.0`).
